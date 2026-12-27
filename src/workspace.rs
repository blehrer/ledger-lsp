//! The workspace index: `specs/` roots, features, and reference resolution.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use crate::lsp::{
    CompletionItem, CompletionItemKind, CompletionItemLabelDetails, CompletionTextEdit, Diagnostic, DiagnosticSeverity,
    Documentation, MarkupContent, MarkupKind, NumberOrString, Position, Range, TextEdit,
};
use aho_corasick::{AhoCorasick, MatchKind};

use crate::code::{self, Language};
use crate::syntax::{self, ContractPath, Def, FileRole, Key, Kind, Parsed, Place, Ref, Role, Span};
use crate::text;

/// Where a file sits: its `specs/` root and, if inside one, its feature.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Loc {
    pub root: Arc<Path>,
    pub feature: Option<Arc<Path>>,
    pub role: FileRole,
}

/// A parsed document or code file.
pub(crate) struct File {
    text: Arc<str>,
    /// For a code file, `text` with only its comments and strings left.
    masked: Option<Box<str>>,
    loc: Loc,
    parsed: Parsed,
    /// Bare key-entity names found in prose, against the feature's entities.
    entity_refs: Vec<Ref>,
}

impl File {
    /// `text` as the contents of `path`, if it is a file the index reads.
    pub(crate) fn parse(path: &Path, text: &str) -> Option<File> {
        let loc = classify(path)?;
        let (parsed, masked) = match loc.role {
            FileRole::Code(language) => {
                let masked = code::mask(language, text);
                let mut parsed = syntax::parse_code(&masked.text, text);
                parsed.paths = syntax::contract_paths_in_code(&masked, text);
                (parsed, Some(masked.text.into()))
            }
            role => {
                let mut parsed = syntax::parse(text, role);
                parsed.paths = syntax::contract_paths(text, &parsed, in_contracts(path));
                (parsed, None)
            }
        };
        Some(File {
            text: text.into(),
            masked,
            loc,
            parsed,
            entity_refs: Vec::new(),
        })
    }

    /// The text references can be in, with the byte offsets of `text`.
    fn citable(&self) -> &str {
        self.masked.as_deref().unwrap_or(&self.text)
    }
}

pub struct Feature {
    pub dir: Arc<Path>,
    pub root: Arc<Path>,
    pub name: Box<str>,
    /// Leading feature number, if the directory name has one.
    pub number: Option<u64>,
    pub title: Option<Box<str>>,
    /// Its Markdown files. A directory without any is not a feature.
    files: BTreeSet<PathBuf>,
    /// Its code files, which use its entity names and define nothing.
    code: BTreeSet<PathBuf>,
    defs: HashMap<Key, Vec<DefLoc>>,
    entities: Option<(Vec<Box<str>>, AhoCorasick)>,
    /// How this feature writes each kind of id (research R4).
    spellings: [Spelling; 7],
}

/// How a feature writes one kind of id: the digit width most of its
/// definitions and local citations use, and for stories whether a dash
/// follows `US`. `None` when nothing shows a spelling.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Spelling {
    width: Option<usize>,
    dash: bool,
}

impl Spelling {
    /// The spelling of one written id (`FR-01301`, `US-001`, `T12`), if it
    /// is an id and not a phrase like "User Story 1".
    fn of(written: &str) -> Option<(usize, bool)> {
        let rest = written.trim_start_matches(|c: char| c.is_ascii_uppercase());
        let dash = rest.starts_with('-');
        let rest = rest.strip_prefix('-').unwrap_or(rest);
        let width = rest.bytes().take_while(u8::is_ascii_digit).count();
        (width > 0 && rest.len() < written.len()).then_some((width, dash))
    }
}

impl Feature {
    fn spelling(&self, kind: Kind) -> Spelling {
        self.spellings[kind as usize]
    }

    /// Whether `ns` names this feature: by its number or its whole name.
    fn is_named(&self, ns: &str) -> bool {
        if ns.bytes().all(|b| b.is_ascii_digit())
            && let Ok(n) = ns.parse::<u64>()
        {
            return self.number == Some(n);
        }
        &*self.name == ns
    }

    /// The ids and entity names this feature defines.
    pub fn keys(&self) -> impl Iterator<Item = &Key> {
        self.defs.keys()
    }
}

#[derive(Clone, Debug)]
pub struct DefLoc {
    pub path: PathBuf,
    pub feature: Arc<Path>,
    pub def: Def,
}

/// One answer to a `workspace/symbol` query.
pub struct Symbol {
    /// The definition's id as a reference from another feature writes it.
    pub name: String,
    pub kind: Kind,
    pub feature: String,
    pub path: PathBuf,
    pub range: Range,
}

/// An entity: the directory of the feature that defines it, and its key.
pub type EntityId = (Arc<Path>, Key);

/// A place that cites an entity.
pub struct Citation {
    pub path: PathBuf,
    pub range: Range,
    /// It matches more definitions than one, as a bare id in code can.
    pub ambiguous: bool,
}

pub enum Resolution<'a> {
    Resolved(Vec<&'a DefLoc>),
    /// The feature (if any) resolved, the entity did not.
    Undefined(Option<&'a Feature>),
    UndefinedNamespace,
    UndefinedParentStory(&'a Feature),
    AmbiguousNamespace(Vec<&'a Feature>),
    AmbiguousDefinition(Vec<&'a DefLoc>),
}

/// The thing under the cursor.
pub enum Hit<'a> {
    Ref(&'a Ref),
    Namespace(&'a Ref),
    Def(&'a Def),
    /// A path, and the contracts it leads to: one, or several if ambiguous.
    Contract(&'a ContractPath, Vec<&'a Path>),
}

/// A file in a `contracts/` folder of a feature, or in the one beside a
/// `specs/` root (spec 008). Its path is its identity.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Contract {
    pub root: Arc<Path>,
    pub feature: Option<Arc<Path>>,
    /// The top of the repository that holds it.
    pub top: PathBuf,
}

#[derive(Default)]
pub struct Workspace {
    files: HashMap<PathBuf, File>,
    features: HashMap<Arc<Path>, Feature>,
    contracts: BTreeMap<PathBuf, Contract>,
}

/// Number of a feature directory name: three or more leading digits, then `-` or the end.
pub fn feature_number(name: &str) -> Option<u64> {
    let digits = name.bytes().take_while(u8::is_ascii_digit).count();
    let rest = &name[digits..];
    (digits >= 3 && (rest.is_empty() || rest.starts_with('-'))).then(|| name[..digits].parse().ok())?
}

/// Where `path` sits, if it is a file the index reads.
pub fn classify(path: &Path) -> Option<Loc> {
    classify_with(path, &mut specs_root)
}

/// Whether `dir` is a `specs/` root that code can cite: one of its
/// directories holds Markdown. Source trees have directories named `specs`
/// too, and a file in one of those cites the project's (spec 003, research R7).
pub fn is_specs_root(dir: &Path) -> bool {
    let entries = |d: &Path| std::fs::read_dir(d).into_iter().flatten().flatten();
    dir.file_name().is_some_and(|n| n == "specs")
        && entries(dir)
            .any(|e| entries(&e.path()).any(|f| Path::new(&f.file_name()).extension() == Some("md".as_ref())))
}

/// The directory that `specs` stands for. Specs can live in a repository of
/// their own, with a link to its `specs/` in the source repository. The index
/// knows them by their real place, so that both repositories name the same
/// files. A link to a directory of another name stays as it is: only
/// a directory named `specs` holds features.
pub fn real_specs(specs: &Path) -> PathBuf {
    let linked = std::fs::symlink_metadata(specs).is_ok_and(|m| m.is_symlink());
    let target = linked.then(|| specs.canonicalize().ok()).flatten();
    target
        .map(without_verbatim)
        .filter(|t| t.file_name().is_some_and(|n| n == "specs"))
        .unwrap_or_else(|| specs.to_path_buf())
}

/// Windows writes a canonical path as `\\?\C:\x`, which no editor sends.
fn without_verbatim(path: PathBuf) -> PathBuf {
    let plain = path.to_str().and_then(|p| p.strip_prefix(r"\\?\"));
    match plain {
        Some(p) if p.as_bytes().get(1) == Some(&b':') => p.into(),
        _ => path,
    }
}

/// `path`, by its real place if it is reached through a linked `specs/`.
pub fn real_path(path: &Path) -> PathBuf {
    let specs = path.ancestors().filter(|d| d.file_name().is_some_and(|n| n == "specs"));
    for dir in specs {
        let real = real_specs(dir);
        if real != dir {
            return path
                .strip_prefix(dir)
                .map_or_else(|_| path.to_path_buf(), |rest| join(&real, rest));
        }
    }
    path.to_path_buf()
}

/// `dir/rest`, without the `/` that joining an empty path would add.
fn join(dir: &Path, rest: &Path) -> PathBuf {
    if rest.as_os_str().is_empty() {
        dir.into()
    } else {
        dir.join(rest)
    }
}

/// The real place of `dir`, if it [is a `specs/` directory](is_specs_root).
pub fn specs_root(dir: &Path) -> Option<Arc<Path>> {
    is_specs_root(dir).then(|| real_specs(dir).into())
}

/// [`classify`], with the caller's own (memoized) [`specs_root`]. Only
/// code files ask it; a Markdown file's place is in its path alone.
pub fn classify_with(path: &Path, root_at: &mut impl FnMut(&Path) -> Option<Arc<Path>>) -> Option<Loc> {
    let language = Language::of(path);
    if language.is_none() && path.extension().is_none_or(|e| e != "md") {
        return None;
    }
    let mut below: Option<&Path> = None;
    for dir in path.ancestors().skip(1) {
        if dir.file_name().is_some_and(|n| n == "specs") && (language.is_none() || root_at(dir).is_some()) {
            let root: Arc<Path> = dir.into();
            let Some(child) = below else {
                return Some(Loc {
                    root,
                    feature: None,
                    role: language.map_or(FileRole::Other, FileRole::Code),
                });
            };
            // Any directory directly under specs/ is a feature; most are
            // numbered, some use other names (`OGC-68-...`, `amr`).
            let rel = path.strip_prefix(child).ok()?;
            let parts: Vec<_> = rel.components().collect();
            let role = match (language, parts.as_slice()) {
                (Some(l), _) => FileRole::Code(l),
                (None, [f]) => syntax::file_role(f.as_os_str().to_str()?),
                (None, [d, _]) if d.as_os_str() == "checklists" => FileRole::Checklist,
                _ => FileRole::Other,
            };
            return Some(Loc {
                root,
                feature: Some(child.into()),
                role,
            });
        }
        if let Some(l) = language
            && let Some(root) = root_at(&dir.join("specs"))
        {
            return Some(Loc {
                root,
                feature: None,
                role: FileRole::Code(l),
            });
        }
        below = Some(dir);
    }
    None
}

/// Whether a folder named `contracts` is above `path`.
fn in_contracts(path: &Path) -> bool {
    path.parent()
        .is_some_and(|d| d.components().any(|c| c.as_os_str() == "contracts"))
}

/// Where `path` sits, if a file there is a contract. `root_at` is as in
/// [`classify_with`].
pub fn contract_with(path: &Path, root_at: &mut impl FnMut(&Path) -> Option<Arc<Path>>) -> Option<Contract> {
    if !in_contracts(path) {
        return None;
    }
    let mut below: Option<&Path> = None;
    for dir in path.ancestors().skip(1) {
        let top = dir.parent()?;
        if dir.file_name()? == "specs"
            && let Some(feature) = below
            && in_contracts(path.strip_prefix(feature).ok()?)
            && let Some(root) = root_at(dir)
        {
            return Some(Contract {
                root,
                feature: Some(feature.into()),
                top: top.into(),
            });
        }
        if dir.file_name()? == "contracts"
            && let Some(root) = root_at(&top.join("specs"))
        {
            return Some(Contract {
                root,
                feature: None,
                top: top.into(),
            });
        }
        below = Some(dir);
    }
    None
}

/// `path` without `.` and `..`, by its text alone.
pub(crate) fn normalized(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            c => out.push(c),
        }
    }
    out
}

/// How a contract begins: the first heading of a Markdown file, or the first
/// lines of another as a code block. `None` if it is empty or not text.
fn beginning(path: &Path) -> Option<String> {
    use std::io::Read;
    /// How much of the file is read, and what is shown of it.
    const BYTES: u64 = 4096;
    const LINES: usize = 5;
    const WIDTH: usize = 200;
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .ok()?
        .take(BYTES)
        .read_to_end(&mut bytes)
        .ok()?;
    let text = match std::str::from_utf8(&bytes) {
        Ok(text) => text,
        // The limit can fall inside a character.
        Err(e) if e.error_len().is_none() => std::str::from_utf8(&bytes[..e.valid_up_to()]).ok()?,
        Err(_) => return None,
    };
    let kind = path.extension().and_then(|e| e.to_str()).unwrap_or_default();
    if kind == "md" {
        let first = syntax::outline(text, &[]).headings.into_iter().next();
        return first.map(|h| h.text.into());
    }
    if text.contains('\0') || text.trim().is_empty() {
        return None;
    }
    let lines = text::lines(text).take(LINES);
    let lines: Vec<String> = lines.map(|l| l.chars().take(WIDTH).collect()).collect();
    let lines = lines.join("\n");
    let fence = "`".repeat(3.max(1 + longest_run(&lines, '`')));
    Some(format!("{fence}{kind}\n{}\n{fence}", lines.trim_end()))
}

/// The length of the longest run of `c` in `text`.
fn longest_run(text: &str, c: char) -> usize {
    text.split(|x| x != c).map(str::len).max().unwrap_or(0)
}

fn is_word_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

impl Workspace {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn file_count(&self) -> usize {
        self.files.len()
    }

    pub fn features(&self) -> impl Iterator<Item = &Feature> {
        self.features.values()
    }

    pub fn paths(&self) -> impl Iterator<Item = &Path> {
        self.files.keys().map(PathBuf::as_path)
    }

    /// `path` as the index holds it, if it does.
    pub fn indexed(&self, path: &Path) -> Option<&Path> {
        self.files.get_key_value(path).map(|(p, _)| p.as_path())
    }

    pub fn text(&self, path: &Path) -> Option<&str> {
        self.files.get(path).map(|f| &*f.text)
    }

    pub fn loc(&self, path: &Path) -> Option<&Loc> {
        self.files.get(path).map(|f| &f.loc)
    }

    /// Paths of every indexed file under `root`.
    pub fn paths_in_root<'a>(&'a self, root: &'a Path) -> impl Iterator<Item = &'a Path> + 'a {
        self.files
            .iter()
            .filter(move |(_, f)| &*f.loc.root == root)
            .map(|(p, _)| p.as_path())
    }

    /// Indexes `text` as the contents of `path`, if it is a file the index
    /// reads. Returns whether that can change what references in other files
    /// resolve to: a definition changed, or a feature appeared (research R9).
    ///
    /// Parsing comes first, so a parser that panics leaves the old entry whole.
    pub fn update(&mut self, path: &Path, text: &str) -> bool {
        File::parse(path, text).is_some_and(|file| self.insert(path, file))
    }

    /// Puts a parsed `file` in the index. Returns the same as [`Self::update`].
    pub(crate) fn insert(&mut self, path: &Path, file: File) -> bool {
        let is_code = file.masked.is_some();
        let old = self.files.get(path).map_or(&[][..], |f| &f.parsed.defs);
        let mut changed = old != file.parsed.defs.as_slice();
        self.detach(path);
        let (root, feature) = (file.loc.root.clone(), file.loc.feature.clone());
        self.files.insert(path.to_path_buf(), file);
        let Some(dir) = feature else { return changed };
        if is_code {
            if let Some(f) = self.features.get_mut(&dir) {
                f.code.insert(path.to_path_buf());
                let refs = self.scan_entities(path);
                self.files.get_mut(path).unwrap().entity_refs = refs;
            }
            return changed;
        }
        if !self.features.contains_key(&dir) {
            changed = true;
            let name: Box<str> = dir.file_name().and_then(|n| n.to_str()).unwrap_or_default().into();
            let code = self
                .files
                .iter()
                .filter(|(_, f)| f.masked.is_some() && f.loc.feature.as_ref() == Some(&dir))
                .map(|(p, _)| p.clone())
                .collect();
            self.features.insert(
                dir.clone(),
                Feature {
                    number: feature_number(&name),
                    name,
                    dir: dir.clone(),
                    root,
                    title: None,
                    files: BTreeSet::new(),
                    code,
                    defs: HashMap::new(),
                    entities: None,
                    spellings: Default::default(),
                },
            );
        }
        self.features.get_mut(&dir).unwrap().files.insert(path.to_path_buf());
        self.rebuild_feature(&dir, Some(path));
        changed
    }

    /// Adds the files of `code`, an index of code files outside every feature.
    /// They belong to no feature, so there is none to rebuild.
    pub fn add_code(&mut self, code: Workspace) {
        debug_assert!(code.features.is_empty() && code.files.values().all(|f| f.loc.feature.is_none()));
        self.files.extend(code.files);
    }

    /// Notes that there is a contract at `path`, or with `None` that there is
    /// not. Only its place is kept, never its text.
    pub fn set_contract(&mut self, path: &Path, contract: Option<Contract>) {
        match contract {
            Some(c) => self.contracts.insert(path.to_path_buf(), c),
            None => self.contracts.remove(path),
        };
    }

    /// Every contract, by path.
    pub fn contract_files(&self) -> impl Iterator<Item = (&Path, &Contract)> {
        self.contracts.iter().map(|(p, c)| (p.as_path(), c))
    }

    /// The contract at `path`, as the index holds its path.
    pub fn contract(&self, path: &Path) -> Option<(&Path, &Contract)> {
        self.contracts.get_key_value(path).map(|(p, c)| (p.as_path(), c))
    }

    /// Every path in `path` that may name a contract.
    pub fn contract_paths(&self, path: &Path) -> &[ContractPath] {
        self.files.get(path).map_or(&[], |f| &f.parsed.paths)
    }

    /// The contracts that `p`, written in `from`, leads to (008:FR-003): none
    /// if it is plain text, and several if it is ambiguous.
    pub fn contracts(&self, from: &Path, p: &ContractPath) -> Vec<&Path> {
        let (Some(loc), Some(beside)) = (self.loc(from), from.parent()) else {
            return vec![];
        };
        let written = Path::new(&*p.path);
        let in_code = matches!(loc.role, FileRole::Code(_));
        let top = loc.root.parent().unwrap_or(&loc.root);
        // Code can reach its `specs/` through a link, and then the top of its
        // own repository comes first.
        let linked = from.ancestors().skip(1).filter(|_| in_code && !from.starts_with(top));
        let mut places: Vec<PathBuf> = Vec::new();
        if let Some(rest) = p.path.strip_prefix('/') {
            places.push(top.join(rest));
        } else {
            places.push(beside.join(written));
            if !p.path.starts_with("../") {
                places.extend(loc.feature.iter().map(|f| f.join(written)));
                places.push(loc.root.join(written));
                places.extend(linked.clone().map(|d| d.join(written)));
                places.push(top.join(written));
            }
        }
        // The first place that has the file wins, also over a contract
        // further on. The disk is asked only when there is one.
        let mut passed: Vec<PathBuf> = Vec::new();
        for place in places {
            let mut place = normalized(&place);
            // `../specs/001-a/contracts/x` through the link.
            if let Some(rest) = linked.clone().find_map(|d| place.strip_prefix(d.join("specs")).ok()) {
                place = loc.root.join(rest);
            }
            if let Some((found, _)) = self.contracts.get_key_value(&place) {
                return match passed.iter().any(|p| p.is_file()) {
                    true => vec![],
                    false => vec![found],
                };
            }
            passed.push(place);
        }
        let one_place = p.path.starts_with('/') || p.path.starts_with("../");
        if one_place || loc.feature.is_some() || p.place == Place::String {
            return vec![];
        }
        let features = self.features.values().filter(|f| f.root == loc.root);
        let named = features.filter_map(|f| self.contracts.get_key_value(&normalized(&f.dir.join(written))));
        let mut found: Vec<&Path> = named.map(|(p, _)| p.as_path()).collect();
        if !found.is_empty() && passed.iter().any(|p| p.is_file()) {
            return vec![];
        }
        found.sort();
        found
    }

    /// Every path that means one of `targets`, however it is written. A file
    /// of another `specs/` root can name one too.
    pub fn contract_citations(&self, targets: &BTreeSet<&Path>) -> Vec<Citation> {
        let mut out = Vec::new();
        let names: BTreeSet<_> = targets.iter().filter_map(|t| t.file_name()).collect();
        for (path, file) in &self.files {
            for p in &file.parsed.paths {
                if !Path::new(&*p.path).file_name().is_some_and(|n| names.contains(n)) {
                    continue;
                }
                let found = self.contracts(path, p);
                if found.iter().any(|c| targets.contains(c)) {
                    out.push(Citation {
                        path: path.clone(),
                        range: p.range,
                        ambiguous: found.len() > 1,
                    });
                }
            }
        }
        out.sort_by(|a, b| (&a.path, a.range.start).cmp(&(&b.path, b.range.start)));
        out
    }

    /// Hover text for contracts, from what the index and the disk hold.
    pub fn describe_contracts(&self, paths: &[&Path], written: &str) -> String {
        let describe = |p: &&Path| {
            let contract = &self.contracts[*p];
            let shown = p.strip_prefix(&contract.top).unwrap_or(p);
            let parts: Vec<_> = shown.components().map(|c| c.as_os_str().to_string_lossy()).collect();
            let mut s = format!("**{}**", parts.join("/"));
            let feature = contract.feature.as_ref().and_then(|f| f.file_name());
            if let Some(name) = feature {
                s.push_str(&format!(" (contract of {})", name.to_string_lossy()));
            }
            s
        };
        match paths {
            [one] => match beginning(one) {
                Some(text) => format!("{}\n\n{text}", describe(one)),
                None => describe(one),
            },
            _ => {
                let each: Vec<String> = paths.iter().map(|p| format!("- {}", describe(p))).collect();
                format!("`{written}` is ambiguous:\n\n{}", each.join("\n"))
            }
        }
    }

    /// Drops `path` from the index. Returns the same as [`Self::update`].
    pub fn remove(&mut self, path: &Path) -> bool {
        let had_defs = self.defs(path).next().is_some();
        let Some(old) = self.detach(path) else { return false };
        let (Some(dir), None) = (old.loc.feature, old.masked) else {
            return false;
        };
        if self.features.get(&dir).is_some_and(|f| f.files.is_empty()) {
            for p in self.features.remove(&dir).unwrap().code {
                self.files.get_mut(&p).unwrap().entity_refs.clear();
            }
            return true;
        }
        self.rebuild_feature(&dir, None);
        had_defs
    }

    fn detach(&mut self, path: &Path) -> Option<File> {
        let old = self.files.remove(path)?;
        if let Some(f) = old.loc.feature.as_ref().and_then(|d| self.features.get_mut(d)) {
            f.files.remove(path);
            f.code.remove(path);
        }
        Some(old)
    }

    /// Recomputes a feature's definitions after `changed` (or a removal).
    fn rebuild_feature(&mut self, dir: &Arc<Path>, changed: Option<&Path>) {
        let Some(feature) = self.features.get(dir) else { return };
        let mut defs: HashMap<Key, Vec<DefLoc>> = HashMap::new();
        let mut title = None;
        let mut spec_entities = BTreeSet::new();
        for p in &feature.files {
            let f = &self.files[p];
            if f.loc.role == FileRole::Spec {
                title = title.or(f.parsed.title.clone());
                spec_entities.extend(f.parsed.defs.iter().map(|d| d.key.clone()));
            }
        }
        // Spellings: counts of (width, dash) per kind, over definitions and
        // the citations of this feature's own ids (no namespace).
        let mut counts: HashMap<Kind, HashMap<(usize, bool), usize>> = HashMap::new();
        for p in &feature.files {
            let f = &self.files[p];
            let lines: Vec<&str> = text::lines(&f.text).collect();
            let written = f.parsed.defs.iter().map(|d| (&d.key, d.range)).chain(
                f.parsed
                    .refs
                    .iter()
                    .filter(|r| r.namespace.is_none())
                    .map(|r| (&r.key, r.range)),
            );
            for (key, range) in written {
                if key.kind == Kind::Entity || range.start.line != range.end.line {
                    continue;
                }
                let Some(line) = lines.get(range.start.line as usize) else {
                    continue;
                };
                let (a, b) = (
                    text::byte_of_col(line, range.start.character),
                    text::byte_of_col(line, range.end.character),
                );
                if let Some(sp) = line.get(a..b).and_then(Spelling::of) {
                    *counts.entry(key.kind).or_default().entry(sp).or_default() += 1;
                }
            }
        }
        let mut spellings = [Spelling::default(); 7];
        for (kind, c) in counts {
            // Most used; on a tie, three digits, then the narrower.
            if let Some(((width, dash), _)) = c
                .into_iter()
                .max_by_key(|&((w, d), n)| (n, w == 3, std::cmp::Reverse(w), d))
            {
                spellings[kind as usize] = Spelling {
                    width: Some(width),
                    dash,
                };
            }
        }
        for p in &feature.files {
            for d in &self.files[p].parsed.defs {
                if d.tentative && !spec_entities.contains(&d.key) {
                    continue;
                }
                defs.entry(d.key.clone()).or_default().push(DefLoc {
                    path: p.clone(),
                    feature: dir.clone(),
                    def: d.clone(),
                });
            }
        }
        let names: Vec<Box<str>> = {
            let mut n: Vec<_> = defs
                .keys()
                .filter(|k| k.kind == Kind::Entity)
                .map(|k| k.name.clone())
                .collect();
            n.sort();
            n
        };
        let entities_changed = feature.entities.as_ref().map_or(&[][..], |(n, _)| n.as_slice()) != names.as_slice();
        let feature = self.features.get_mut(dir).unwrap();
        feature.defs = defs;
        feature.title = title;
        feature.spellings = spellings;
        if entities_changed {
            feature.entities = (!names.is_empty()).then(|| {
                let ac = AhoCorasick::builder()
                    .match_kind(MatchKind::LeftmostLongest)
                    .build(names.iter().map(|n| n.as_bytes()))
                    .expect("entity automaton");
                (names, ac)
            });
        }
        let rescan: Vec<PathBuf> = match (entities_changed, changed) {
            (false, Some(p)) => vec![p.to_path_buf()],
            (false, None) => vec![],
            (true, _) => feature.files.iter().chain(&feature.code).cloned().collect(),
        };
        for p in rescan {
            let refs = self.scan_entities(&p);
            self.files.get_mut(&p).unwrap().entity_refs = refs;
        }
    }

    fn scan_entities(&self, path: &Path) -> Vec<Ref> {
        let file = &self.files[path];
        let Some((names, ac)) = file
            .loc
            .feature
            .as_ref()
            .and_then(|d| self.features.get(d)?.entities.as_ref())
        else {
            return Vec::new();
        };
        let taken: Vec<&Range> = file
            .parsed
            .refs
            .iter()
            .map(|r| &r.range)
            .chain(file.parsed.defs.iter().map(|d| &d.range))
            .collect();
        let mut out = Vec::new();
        for (no, (line, original)) in text::lines(file.citable()).zip(text::lines(&file.text)).enumerate() {
            let no = no as u32;
            if file.parsed.is_skipped(no) {
                continue;
            }
            let bytes = line.as_bytes();
            for m in ac.find_iter(line) {
                let (s, e) = (m.start(), m.end());
                if (s > 0 && is_word_byte(bytes[s - 1])) || (e < bytes.len() && is_word_byte(bytes[e])) {
                    continue;
                }
                let range = text::range(no, original, s, e);
                if taken.iter().any(|t| {
                    t.start.line == no
                        && t.start.character < range.end.character
                        && range.start.character < t.end.character
                }) {
                    continue;
                }
                out.push(Ref {
                    key: Key::new(Kind::Entity, names[m.pattern().as_usize()].clone()),
                    namespace: None,
                    range,
                    role: Role::Plain,
                });
            }
        }
        out
    }

    /// Every reference in `path`, in document order.
    pub fn refs(&self, path: &Path) -> impl Iterator<Item = &Ref> {
        self.files
            .get(path)
            .into_iter()
            .flat_map(|f| f.parsed.refs.iter().chain(f.entity_refs.iter()))
    }

    pub fn defs(&self, path: &Path) -> impl Iterator<Item = &Def> {
        self.files.get(path).into_iter().flat_map(|f| f.parsed.defs.iter())
    }

    pub fn hit(&self, path: &Path, pos: Position) -> Option<Hit<'_>> {
        if let Some(r) = self.refs(path).find(|r| text::contains(&r.range, pos)) {
            return Some(match &r.namespace {
                Some((_, ns)) if text::contains(ns, pos) => Hit::Namespace(r),
                _ => Hit::Ref(r),
            });
        }
        if let Some(d) = self.defs(path).find(|d| text::contains(&d.range, pos)) {
            return Some(Hit::Def(d));
        }
        let mut paths = self
            .contract_paths(path)
            .iter()
            .filter(|p| text::contains(&p.range, pos));
        paths.find_map(|p| {
            let found = self.contracts(path, p);
            (!found.is_empty()).then_some(Hit::Contract(p, found))
        })
    }

    pub fn features_named<'a>(&'a self, root: &Path, ns: &str) -> Vec<&'a Feature> {
        let mut v: Vec<_> = self
            .features
            .values()
            .filter(|f| &*f.root == root && f.is_named(ns))
            .collect();
        v.sort_by(|a, b| a.name.cmp(&b.name));
        v
    }

    fn lookup<'a>(&'a self, feature: &'a Feature, r: &Ref) -> Resolution<'a> {
        let defs: Vec<&DefLoc> = feature.defs.get(&r.key).map(|v| v.iter().collect()).unwrap_or_default();
        match defs.len() {
            0 if r.role == Role::Parent => Resolution::UndefinedParentStory(feature),
            0 => Resolution::Undefined(Some(feature)),
            1 => Resolution::Resolved(defs),
            _ if r.key.kind == Kind::Entity => {
                let files: BTreeSet<_> = defs.iter().map(|d| &d.path).collect();
                if files.len() == defs.len() {
                    Resolution::Resolved(defs)
                } else {
                    Resolution::AmbiguousDefinition(defs)
                }
            }
            _ => Resolution::AmbiguousDefinition(defs),
        }
    }

    pub fn resolve<'a>(&'a self, from: &Path, r: &Ref) -> Resolution<'a> {
        let Some(loc) = self.loc(from) else {
            return Resolution::Undefined(None);
        };
        if let Some((ns, _)) = &r.namespace {
            let found = self.features_named(&loc.root, ns);
            return match found.as_slice() {
                [] => Resolution::UndefinedNamespace,
                [f] => self.lookup(f, r),
                _ => Resolution::AmbiguousNamespace(found),
            };
        }
        if let Some(f) = loc.feature.as_ref().and_then(|d| self.features.get(d)) {
            return self.lookup(f, r);
        }
        // A file at the top of a root: search every feature of the root.
        let mut defs: Vec<&DefLoc> = self
            .features
            .values()
            .filter(|f| f.root == loc.root)
            .filter_map(|f| f.defs.get(&r.key))
            .flatten()
            .collect();
        defs.sort_by(|a, b| a.path.cmp(&b.path));
        let features: BTreeSet<_> = defs.iter().map(|d| &d.feature).collect();
        match features.len() {
            0 => Resolution::Undefined(None),
            1 => Resolution::Resolved(defs),
            _ => Resolution::AmbiguousDefinition(defs),
        }
    }

    /// The entities (feature, key) a resolution points at.
    pub fn symbols(res: &Resolution, key: &Key) -> BTreeSet<EntityId> {
        match res {
            Resolution::Resolved(d) | Resolution::AmbiguousDefinition(d) => {
                d.iter().map(|d| (d.feature.clone(), key.clone())).collect()
            }
            Resolution::Undefined(Some(f)) | Resolution::UndefinedParentStory(f) => {
                [(f.dir.clone(), key.clone())].into()
            }
            _ => BTreeSet::new(),
        }
    }

    /// The file that stands for the whole feature: its spec, else its first.
    pub fn spec_md(&self, f: &Feature) -> Option<PathBuf> {
        f.files
            .iter()
            .find(|p| self.files[*p].loc.role == FileRole::Spec)
            .or(f.files.first())
            .cloned()
    }

    pub fn definition(&self, path: &Path, pos: Position) -> Vec<(PathBuf, Range)> {
        match self.hit(path, pos) {
            Some(Hit::Ref(r)) => match self.resolve(path, r) {
                Resolution::Resolved(d) | Resolution::AmbiguousDefinition(d) => {
                    d.into_iter().map(|d| (d.path.clone(), d.def.range)).collect()
                }
                _ => vec![],
            },
            Some(Hit::Namespace(r)) => {
                let root = &self.files[path].loc.root;
                let ns = &r.namespace.as_ref().unwrap().0;
                self.features_named(root, ns)
                    .into_iter()
                    .filter_map(|f| self.spec_md(f))
                    .map(|p| (p, Range::default()))
                    .collect()
            }
            Some(Hit::Def(d)) => vec![(path.to_path_buf(), d.range)],
            Some(Hit::Contract(_, found)) => at_first_line(&found),
            None => vec![],
        }
    }

    pub fn references(&self, path: &Path, pos: Position, include_declaration: bool) -> Vec<(PathBuf, Range)> {
        let Some(loc) = self.loc(path) else { return vec![] };
        let targets = match self.hit(path, pos) {
            Some(Hit::Ref(r)) => Self::symbols(&self.resolve(path, r), &r.key),
            Some(Hit::Def(d)) => match &loc.feature {
                Some(f) => [(f.clone(), d.key.clone())].into(),
                None => BTreeSet::new(),
            },
            Some(Hit::Contract(_, found)) => return self.contract_references(&found, include_declaration),
            _ => BTreeSet::new(),
        };
        if targets.is_empty() {
            return vec![];
        }
        let mut out = Vec::new();
        if include_declaration {
            for (dir, key) in &targets {
                out.extend(self.defs_of(dir, key).iter().map(|d| (d.path.clone(), d.def.range)));
            }
        }
        let cited = self.citations(&loc.root, &targets).into_iter();
        out.extend(cited.map(|c| (c.path, c.range)));
        out.sort_by(|a, b| {
            (&a.0, a.1.start.line, a.1.start.character).cmp(&(&b.0, b.1.start.line, b.1.start.character))
        });
        out.dedup();
        out
    }

    /// The places that mean one of `contracts`, with the files themselves
    /// first if `include_declaration`.
    pub fn contract_references(&self, contracts: &[&Path], include_declaration: bool) -> Vec<(PathBuf, Range)> {
        let mut out = if include_declaration {
            at_first_line(contracts)
        } else {
            vec![]
        };
        let cited = self.contract_citations(&contracts.iter().copied().collect());
        out.extend(cited.into_iter().map(|c| (c.path, c.range)));
        out
    }

    /// Where feature `dir` defines `key`, by path and line.
    pub fn defs_of(&self, dir: &Path, key: &Key) -> &[DefLoc] {
        let defs = self.features.get(dir).and_then(|f| f.defs.get(key));
        defs.map_or(&[], Vec::as_slice)
    }

    /// Every place under `root` that cites one of `targets`.
    pub fn citations(&self, root: &Path, targets: &BTreeSet<EntityId>) -> Vec<Citation> {
        let mut out = Vec::new();
        let kinds: BTreeSet<&Key> = targets.iter().map(|(_, k)| k).collect();
        // Whether a reference cites a target, and if so whether ambiguously.
        let cites = |p, r: &Ref| {
            let res = self.resolve(p, r);
            let ambiguous = matches!(res, Resolution::AmbiguousDefinition(_));
            (!Self::symbols(&res, &r.key).is_disjoint(targets)).then_some(ambiguous)
        };
        // A bare id outside every feature is looked up in all of them, with
        // the same answer wherever it is; code is full of them.
        let mut bare: HashMap<&Key, Option<bool>> = HashMap::new();
        for p in self.paths_in_root(root) {
            let home = self.files[p].loc.feature.as_ref();
            let homeless = home.is_none_or(|d| !self.features.contains_key(d));
            let between = self.files[p].parsed.spans.iter().flat_map(|s| {
                kinds.iter().filter(|k| s.covers(k)).map(|&k| Ref {
                    key: k.clone(),
                    namespace: s.namespace.clone(),
                    range: s.range,
                    role: Role::Plain,
                })
            });
            let between: Vec<Ref> = between.collect();
            for r in self.refs(p).chain(&between).filter(|r| kinds.contains(&r.key)) {
                let found = if homeless && r.namespace.is_none() {
                    let key = kinds.get(&r.key).unwrap();
                    *bare.entry(key).or_insert_with(|| cites(p, r))
                } else {
                    cites(p, r)
                };
                if let Some(ambiguous) = found {
                    out.push(Citation {
                        path: p.to_path_buf(),
                        range: r.range,
                        ambiguous,
                    });
                }
            }
        }
        out
    }

    /// What `path` cites, in its references and between the ends of its id
    /// ranges: the place, the definitions, and whether they are ambiguous.
    pub fn cited_in<'a>(&'a self, path: &Path) -> Vec<(Range, Vec<&'a DefLoc>, bool)> {
        let Some(file) = self.files.get(path) else {
            return vec![];
        };
        let between = file.parsed.spans.iter().flat_map(|s| {
            let named = s.namespace.as_ref();
            let features = match named {
                Some((ns, _)) => self.features_named(&file.loc.root, ns),
                None => file.loc.feature.iter().filter_map(|d| self.features.get(d)).collect(),
            };
            let keys: BTreeSet<&Key> = features.into_iter().flat_map(Feature::keys).collect();
            keys.into_iter().filter(|k| s.covers(k)).map(|k| Ref {
                key: k.clone(),
                namespace: s.namespace.clone(),
                range: s.range,
                role: Role::Plain,
            })
        });
        let between: Vec<Ref> = between.collect();
        let cited = self.refs(path).chain(&between);
        cited
            .filter_map(|r| match self.resolve(path, r) {
                Resolution::Resolved(d) => Some((r.range, d, false)),
                Resolution::AmbiguousDefinition(d) => Some((r.range, d, true)),
                _ => None,
            })
            .collect()
    }

    /// Every place outside `f` that cites an entity of it, with the entity,
    /// and how many are left out because they match other features too
    /// (spec 005, FR-013).
    pub fn citations_into<'a>(&'a self, f: &'a Feature) -> (Vec<(Citation, &'a Key)>, usize) {
        let (mut out, mut left_out) = (Vec::new(), 0);
        // Whether `r` cites `f` alone, and if so whether ambiguously.
        let cites = |p, r: &Ref| match self.resolve(p, r) {
            Resolution::Resolved(d) => d.iter().all(|d| d.feature == f.dir).then_some(false),
            Resolution::AmbiguousDefinition(d) => d.iter().all(|d| d.feature == f.dir).then_some(true),
            _ => None,
        };
        // As in `citations`: the same bare id has the same answer everywhere.
        let mut bare: HashMap<&Key, Option<bool>> = HashMap::new();
        for p in self.paths_in_root(&f.root) {
            let file = &self.files[p];
            let home = file.loc.feature.as_ref();
            if home == Some(&f.dir) {
                continue;
            }
            let homeless = home.is_none_or(|d| !self.features.contains_key(d));
            // Only these can cross features. Asking first is what makes this
            // fast enough: resolving a bare id in code tries every feature.
            let crosses = |ns: &Option<(Box<str>, Range)>| ns.as_ref().map_or(homeless, |(ns, _)| f.is_named(ns));
            // A bare range whose ends another feature defines may be that
            // feature's, whatever this one has between them.
            let others = || self.features.values().filter(|g| g.root == f.root && g.dir != f.dir);
            let shared = |s: &&Span| {
                let ends = |g: &Feature| [&s.from, &s.to].into_iter().any(|k| g.defs.contains_key(k));
                s.namespace.is_none() && others().any(ends)
            };
            let spans = file.parsed.spans.iter().filter(|s| crosses(&s.namespace) && !shared(s));
            let between = spans.flat_map(|s| {
                f.keys().filter(|k| s.covers(k)).map(|k| Ref {
                    key: k.clone(),
                    namespace: s.namespace.clone(),
                    range: s.range,
                    role: Role::Plain,
                })
            });
            let between: Vec<Ref> = between.collect();
            for r in self.refs(p).chain(&between).filter(|r| crosses(&r.namespace)) {
                let Some((key, _)) = f.defs.get_key_value(&r.key) else {
                    continue;
                };
                let found = match r.namespace {
                    None => *bare.entry(key).or_insert_with(|| cites(p, r)),
                    Some(_) => cites(p, r),
                };
                let Some(ambiguous) = found else {
                    left_out += 1;
                    continue;
                };
                let (path, range) = (p.to_path_buf(), r.range);
                out.push((Citation { path, range, ambiguous }, key));
            }
        }
        (out, left_out)
    }

    /// The files of `f`, its code included.
    pub fn files_of<'a>(&self, f: &'a Feature) -> impl Iterator<Item = &'a Path> {
        f.files.iter().chain(&f.code).map(PathBuf::as_path)
    }

    /// How many references in `path` have a namespace that several features share.
    pub fn shared_namespaces(&self, path: &Path) -> usize {
        let Some(loc) = self.loc(path) else { return 0 };
        let named = self.refs(path).filter_map(|r| r.namespace.as_ref());
        named
            .filter(|(ns, _)| self.features_named(&loc.root, ns).len() > 1)
            .count()
    }

    /// A definition's id as its own feature writes it.
    pub fn local_id(&self, d: &DefLoc) -> String {
        spell(&d.def.key, self.features[&d.feature].spelling(d.def.key.kind))
    }

    /// A definition's id as a reference from another feature writes it.
    pub fn qualified_id(&self, d: &DefLoc) -> String {
        let f = &self.features[&d.feature];
        let id = self.local_id(d);
        self.namespace_for(f).map_or(id.clone(), |ns| format!("{ns}:{id}"))
    }

    /// The feature whose directory was written as `dir` in a client's `data`.
    /// A lossy path names a directory that is not UTF-8 (`data` is JSON).
    pub fn feature_at(&self, dir: &str) -> Option<&Feature> {
        self.features
            .get(Path::new(dir))
            .or_else(|| self.features.values().find(|f| f.dir.to_string_lossy() == dir))
    }

    fn describe(&self, d: &DefLoc, root: &Path) -> String {
        let f = &self.features[&d.feature];
        let rel = d.path.strip_prefix(root.parent().unwrap_or(root)).unwrap_or(&d.path);
        let mut s = format!("**{}** `{}` · {}", d.def.key.kind.label(), d.def.key.display(), f.name);
        if let Some(t) = &f.title {
            s.push_str(&format!(" ({t})"));
        }
        if !d.def.text.is_empty() {
            s.push_str(&format!("\n\n{}", d.def.text));
        }
        s.push_str(&format!("\n\n*{}:{}*", rel.display(), d.def.range.start.line + 1));
        s
    }

    /// Hover text for the definitions a reference resolves to.
    fn defs_text(&self, defs: &[&DefLoc], ambiguous: bool, root: &Path) -> String {
        let body = defs
            .iter()
            .map(|d| self.describe(d, root))
            .collect::<Vec<_>>()
            .join("\n\n---\n\n");
        match (ambiguous, defs.first()) {
            (true, Some(d)) => format!("`{}` is ambiguous:\n\n{body}", d.def.key.display()),
            _ => body,
        }
    }

    pub fn hover(&self, path: &Path, pos: Position) -> Option<(String, Range)> {
        let loc = self.loc(path)?;
        let (r, res) = match self.hit(path, pos)? {
            Hit::Ref(r) => (r, self.resolve(path, r)),
            Hit::Namespace(r) => {
                let ns = &r.namespace.as_ref()?.0;
                let fs = self.features_named(&loc.root, ns);
                let text = match fs.as_slice() {
                    [] => format!("No feature `{ns}` in this specs root"),
                    _ => fs
                        .iter()
                        .map(|f| {
                            format!(
                                "**Feature** `{}`{}",
                                f.name,
                                f.title.as_ref().map(|t| format!(" ({t})")).unwrap_or_default()
                            )
                        })
                        .collect::<Vec<_>>()
                        .join("\n\n"),
                };
                return Some((text, r.namespace.as_ref()?.1));
            }
            Hit::Def(d) => {
                let f = self.features.get(loc.feature.as_ref()?)?;
                let defs = f.defs.get(&d.key)?;
                let me = defs.iter().find(|x| x.path == path && x.def.range == d.range)?;
                return Some((self.describe(me, &loc.root), d.range));
            }
            Hit::Contract(p, found) => return Some((self.describe_contracts(&found, &p.path), p.range)),
        };
        let id = r.key.display();
        let text = match res {
            Resolution::Resolved(d) => self.defs_text(&d, false, &loc.root),
            Resolution::AmbiguousDefinition(d) => self.defs_text(&d, true, &loc.root),
            Resolution::AmbiguousNamespace(fs) => format!(
                "`{}` matches {} features: {}",
                r.namespace.as_ref()?.0,
                fs.len(),
                fs.iter()
                    .map(|f| format!("`{}`", f.name))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            Resolution::Undefined(Some(f)) => format!("`{id}` is not defined in `{}`", f.name),
            Resolution::Undefined(None) => format!("`{id}` is not defined in any feature"),
            Resolution::UndefinedParentStory(f) => format!("Parent story `{id}` is not defined in `{}`", f.name),
            Resolution::UndefinedNamespace => format!("No feature `{}` in this specs root", r.namespace.as_ref()?.0),
        };
        Some((text, r.range))
    }

    pub fn diagnostics(&self, path: &Path) -> Vec<Diagnostic> {
        let mut out = Vec::new();
        let diag = |range, severity, code: &str, message: String| Diagnostic {
            range,
            severity: Some(severity),
            code: Some(NumberOrString::String(code.into())),
            source: Some("speckit-ls".into()),
            message,
            ..Default::default()
        };
        let in_code = self.loc(path).is_some_and(|l| matches!(l.role, FileRole::Code(_)));
        for r in self.refs(path) {
            let id = r.key.display();
            let d = match self.resolve(path, r) {
                Resolution::Resolved(_) => continue,
                // Only an unqualified id in a file at the top of specs/ resolves
                // with no feature; that file cannot know what is missing.
                Resolution::Undefined(None) => continue,
                Resolution::Undefined(Some(f)) => diag(
                    r.range,
                    DiagnosticSeverity::WARNING,
                    "undefined",
                    format!("{id} is not defined in {}", f.name),
                ),
                Resolution::UndefinedNamespace => {
                    let (ns, range) = r.namespace.as_ref().unwrap();
                    diag(
                        *range,
                        DiagnosticSeverity::ERROR,
                        "undefined-parent",
                        format!("No feature {ns} in this specs root"),
                    )
                }
                Resolution::UndefinedParentStory(f) => diag(
                    r.range,
                    DiagnosticSeverity::ERROR,
                    "undefined-parent",
                    format!("Parent story {id} is not defined in {}", f.name),
                ),
                Resolution::AmbiguousNamespace(fs) => {
                    let (ns, range) = r.namespace.as_ref().unwrap();
                    diag(
                        *range,
                        DiagnosticSeverity::ERROR,
                        "ambiguous",
                        format!(
                            "{ns} matches {}; use the full directory name",
                            fs.iter().map(|f| &*f.name).collect::<Vec<_>>().join(", ")
                        ),
                    )
                }
                Resolution::AmbiguousDefinition(d) => diag(
                    r.range,
                    // Code cites bare ids all the time, and most are defined
                    // by many features (spec 003, FR-007).
                    if in_code && r.namespace.is_none() {
                        DiagnosticSeverity::HINT
                    } else {
                        DiagnosticSeverity::WARNING
                    },
                    "ambiguous",
                    format!(
                        "{id} has {} definitions: {}",
                        d.len(),
                        d.iter()
                            .map(|d| format!(
                                "{}:{}",
                                d.path
                                    .strip_prefix(&*d.feature)
                                    .map(|p| format!("{}/{}", self.features[&d.feature].name, p.display()))
                                    .unwrap_or_default(),
                                d.def.range.start.line + 1
                            ))
                            .collect::<Vec<_>>()
                            .join(", ")
                    ),
                ),
            };
            out.push(d);
        }
        out
    }
}

/// Each file as a place: its first line.
fn at_first_line(files: &[&Path]) -> Vec<(PathBuf, Range)> {
    files.iter().map(|f| (f.to_path_buf(), Range::default())).collect()
}

// Completion (feature 002). The prefix rules are the EBNF in
// specs/002-reference-completion/contracts/completion.md; each
// `// completion: <rule>` marker names the production the code next to it
// implements, and `syntax::tests::grammar_rules` keeps them in step.

/// What the text before the cursor asks completion for
/// (data-model.md, Completion Context).
#[derive(Debug, PartialEq, Eq)]
pub struct CompletionContext {
    /// Text from the token's start to the cursor.
    pub token: String,
    /// Range an accepted item replaces.
    pub replace: Range,
    /// The namespace before `:`, if any.
    pub namespace: Option<String>,
    /// Id, name or namespace text after any namespace.
    pub prefix: String,
    /// The cursor is inside a task's story marker.
    pub marker: bool,
}

impl CompletionContext {
    /// A bare namespace prefix (`00`, `001-ph`): no `:` yet.
    fn is_namespace_prefix(&self) -> bool {
        self.namespace.is_none() && !self.marker && self.prefix.starts_with(|c: char| c.is_ascii_digit())
    }
}

fn is_token_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, ':' | '.' | '-' | '_')
}

// completion: reference-prefix
// completion: id-prefix
// completion: id-digits
static ID_PREFIX: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
    regex::Regex::new(concat!(
        r"^(?:(?:N?FR|SC)(?:-(?:[0-9]+(?:\.[0-9]*)*[a-z]?)?)?",
        r"|US-?(?:P?(?:[0-9]+[A-Za-z]?)?)",
        r"|T[0-9]+[a-z]?",
        r"|CHK[0-9]*)$",
    ))
    .unwrap()
});

// completion: namespace-prefix
static NAMESPACE_PREFIX: std::sync::LazyLock<regex::Regex> =
    std::sync::LazyLock::new(|| regex::Regex::new(r"^[0-9]{2}[-a-z0-9]*$").unwrap());

/// 001's `namespace` production, as a whole token.
static NAMESPACE: std::sync::LazyLock<regex::Regex> =
    std::sync::LazyLock::new(|| regex::Regex::new(r"^[0-9]{3,}(?:-[a-z0-9]+)*$").unwrap());

// completion: name-prefix
static NAME_PREFIX: std::sync::LazyLock<regex::Regex> =
    std::sync::LazyLock::new(|| regex::Regex::new(r"^[A-Z][A-Za-z0-9_]*$").unwrap());

/// The lead of a `tasks.md` task line, up to its task id.
static TASK_LEAD: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
    regex::Regex::new(r"^[ \t]*(?:[-*+]|[0-9]+\.)[ \t]+\[[ xX]\][ \t]+\*{0,2}T[0-9]{3,}[a-z]?\*{0,2}").unwrap()
});

/// A story id typed inside a marker, possibly empty.
static MARKER_PREFIX: std::sync::LazyLock<regex::Regex> =
    std::sync::LazyLock::new(|| regex::Regex::new(r"^(?:US-?(?:P?(?:[0-9]+[A-Za-z]?)?))?$").unwrap());

/// Parses the completion context at `col` in `line` (contracts/completion.md).
pub fn completion_context(line_no: u32, line: &str, col: u32, role: FileRole) -> Option<CompletionContext> {
    masked_context(line_no, line, line, col, role)
}

/// [`completion_context`] in a code file's line, of which `line` has only the
/// comments and strings left. Columns count the characters of `original`.
fn masked_context(line_no: u32, line: &str, original: &str, col: u32, role: FileRole) -> Option<CompletionContext> {
    let cursor = text::byte_of_col(original, col);
    let before = &line[..cursor];
    let start = before
        .char_indices()
        .rev()
        .take_while(|&(_, c)| is_token_char(c))
        .last()
        .map_or(cursor, |(i, _)| i);
    // Extend over the rest of a reference under the cursor (FR-009), but not
    // over sentence punctuation after it.
    let after = &line[cursor..];
    let mut end = cursor + after.find(|c: char| !is_token_char(c)).unwrap_or(after.len());
    while end > cursor && line[..end].ends_with(['.', ':', '-']) {
        end -= 1;
    }
    let token = &line[start..cursor];
    let replace = text::range(line_no, original, start, end);
    let prev = line[..start].chars().next_back();

    if role == FileRole::Tasks
        && prev == Some('[')
        && TASK_LEAD.find(line).is_some_and(|m| m.end() < start)
        && MARKER_PREFIX.is_match(token)
    {
        // Replace the rest of a story id under the cursor, but not the P of
        // a `[P]` marker the cursor sits in front of.
        let end = if MARKER_PREFIX.is_match(&line[start..end]) {
            end
        } else {
            cursor
        };
        return Some(CompletionContext {
            token: token.to_string(),
            replace: text::range(line_no, original, start, end),
            namespace: None,
            prefix: token.to_string(),
            marker: true,
        });
    }
    // A key after "/" or "#" is a path or anchor, not a reference (001's ns-context).
    if token.is_empty() || matches!(prev, Some('/' | '#')) {
        return None;
    }
    let (namespace, prefix) = match token.split_once(':') {
        Some((ns, rest)) => {
            let ok =
                NAMESPACE.is_match(ns) && (rest.is_empty() || ID_PREFIX.is_match(rest) || NAME_PREFIX.is_match(rest));
            if !ok {
                return None;
            }
            (Some(ns.to_string()), rest.to_string())
        }
        None if ID_PREFIX.is_match(token) || NAMESPACE_PREFIX.is_match(token) => (None, token.to_string()),
        None => return None,
    };
    Some(CompletionContext {
        token: token.to_string(),
        replace,
        namespace,
        prefix,
        marker: false,
    })
}

/// The kind letters and the rest of a typed id prefix.
fn split_id_prefix(prefix: &str) -> Option<(Kind, &str)> {
    for (lead, kind) in [
        ("NFR", Kind::Nfr),
        ("FR", Kind::Fr),
        ("SC", Kind::Sc),
        ("US", Kind::Story),
        ("CHK", Kind::Check),
        ("T", Kind::Task),
    ] {
        if let Some(rest) = prefix.strip_prefix(lead) {
            let rest = match kind {
                Kind::Fr | Kind::Nfr | Kind::Sc | Kind::Story => rest.strip_prefix('-').unwrap_or(rest),
                _ => rest,
            };
            return Some((kind, rest));
        }
    }
    None
}

/// Whether a typed id prefix matches `key` (research R4). Typed digits
/// that start with `0` are read as a padded spelling: the key's number,
/// padded to the typed digits' width or to the feature's (three digits when
/// it shows none), must start with them. So `FR-001` matches FR-1 but not
/// FR-12, and `FR-013` matches FR-01301 where ids have five digits. Other typed digits
/// follow 001's value rule: `FR-1` matches 1, 10 to 19 and 100 and up. No
/// allocation: this runs for every key of every feature on each keystroke.
fn id_matches(prefix: &str, key: &Key, spelling: Spelling) -> bool {
    let Some((kind, typed)) = split_id_prefix(prefix) else {
        return false;
    };
    if kind != key.kind {
        return false;
    }
    let n = &*key.name;
    let (p_typed, t) = typed.strip_prefix('P').map_or((false, typed), |r| (true, r));
    let (p_def, d) = n.strip_prefix('P').map_or((false, n), |r| (true, r));
    if p_typed != p_def {
        return t.is_empty() && !p_typed;
    }
    // Story ids are stored upper-cased (US1A); a suffix may be typed in
    // either case, as 001's grammar reads it.
    let starts = |d: &str, t: &str| d.len() >= t.len() && d.as_bytes()[..t.len()].eq_ignore_ascii_case(t.as_bytes());
    if !t.starts_with('0') {
        return starts(d.trim_start_matches('0'), t);
    }
    let run = d.bytes().take_while(u8::is_ascii_digit).count();
    if run == 0 {
        return false;
    }
    // As wide as the typed digits (T009a), or as the feature writes ids
    // (013 of 01301); never narrower than the number itself.
    let typed_run = t.bytes().take_while(u8::is_ascii_digit).count();
    let padded_starts = |width: usize| {
        let (lead, rest) = t.split_at((width - run).min(t.len()));
        lead.bytes().all(|b| b == b'0') && starts(d, rest)
    };
    padded_starts(typed_run.max(run)) || padded_starts(spelling.width.unwrap_or(3).max(run))
}

/// `key` as `spelling` writes it, if that spelling still names `key`
/// (FR-006); otherwise the canonical `Key::display`.
fn spell(key: &Key, spelling: Spelling) -> String {
    let canonical = key.display();
    let (Some(width), false) = (spelling.width, key.name.starts_with('P')) else {
        return canonical;
    };
    let lead = match key.kind {
        Kind::Fr => "FR-",
        Kind::Nfr => "NFR-",
        Kind::Sc => "SC-",
        Kind::Task => "T",
        Kind::Check => "CHK",
        Kind::Story if spelling.dash => "US-",
        Kind::Story => "US",
        Kind::Entity => return canonical,
    };
    let n = &*key.name;
    let digits = n.trim_start_matches('0');
    let run = digits.bytes().take_while(u8::is_ascii_digit).count();
    let written = format!("{lead}{}{digits}", "0".repeat(width.saturating_sub(run)));
    if written == canonical || syntax::key_of_id(&written).as_ref() == Some(key) {
        written
    } else {
        canonical
    }
}

/// Most items in one answer (FR-012). A short prefix matches thousands in
/// a large root; the client asks again as the user types.
const MAX_ITEMS: usize = 200;

/// Whether a feature defines `key` more than once. Data-model entities may
/// be defined once per file (a heading and a spec.md list item).
fn defined_twice(key: &Key, defs: &[&DefLoc]) -> bool {
    defs.len() > 1
        && (key.kind != Kind::Entity || {
            let files: BTreeSet<_> = defs.iter().map(|d| &d.path).collect();
            files.len() < defs.len()
        })
}

/// How well a workspace symbol query's id or name fits `key`: 0 names it, by
/// value like a reference; 1 starts an id; 2 is part of an entity's name.
/// Case is ignored, as in an editor's symbol search.
fn symbol_rank(typed: &str, key: &Key, spelling: Spelling) -> Option<u8> {
    if typed.is_empty() {
        return Some(1);
    }
    if key.kind == Kind::Entity {
        let (name, typed) = (key.name.to_lowercase(), typed.to_lowercase());
        return name.contains(&typed).then(|| if name == typed { 0 } else { 2 });
    }
    let upper = typed.to_uppercase();
    let id = if ID_PREFIX.is_match(typed) { typed } else { &upper };
    if syntax::key_of_id(id).as_ref() == Some(key) || syntax::key_of_id(typed).as_ref() == Some(key) {
        return Some(0);
    }
    (ID_PREFIX.is_match(id) && id_matches(id, key, spelling)).then_some(1)
}

/// Text to sort ids by: kind, then the id with its digit run padded.
fn sort_key(key: &Key) -> String {
    let n = &key.name;
    let digits = n.trim_start_matches('P');
    let end = digits.find(|c: char| !c.is_ascii_digit()).unwrap_or(digits.len());
    format!("{:02}{:0>10}{}", key.kind as u8, &digits[..end], &digits[end..])
}

impl Workspace {
    /// The shortest namespace that names `f` alone in its root, if 001's
    /// `namespace` production can spell one (research R5).
    pub fn namespace_for(&self, f: &Feature) -> Option<String> {
        let number = f.number?;
        let shared = self
            .features
            .values()
            .filter(|g| g.root == f.root && g.number == Some(number))
            .count()
            > 1;
        let ns = if shared {
            f.name.to_string()
        } else {
            f.name[..f.name.bytes().take_while(u8::is_ascii_digit).count()].to_string()
        };
        NAMESPACE.is_match(&ns).then_some(ns)
    }

    /// Every definition `f` holds, in id order (the order completion ranks
    /// ids in), then by file and line.
    pub fn ids<'a>(&'a self, f: &'a Feature) -> Vec<&'a DefLoc> {
        let mut v: Vec<&DefLoc> = f.defs.values().flatten().collect();
        v.sort_by_cached_key(|d| {
            (
                sort_key(&d.def.key),
                d.def.key.name.clone(),
                d.path.clone(),
                d.def.range.start.line,
            )
        });
        v
    }

    fn sorted_features(&self, root: &Path) -> Vec<&Feature> {
        let mut v: Vec<&Feature> = self.features.values().filter(|f| &*f.root == root).collect();
        v.sort_by(|a, b| a.name.cmp(&b.name));
        v
    }

    /// Completion items at `pos` in `path` (contracts/completion.md).
    /// `label_details` says whether the client shows `labelDetails`.
    pub fn completion(&self, path: &Path, pos: Position, label_details: bool) -> Vec<CompletionItem> {
        let Some(file) = self.files.get(path) else {
            return vec![];
        };
        if file.parsed.is_skipped(pos.line) {
            return vec![];
        }
        let line_of = |t| text::lines(t).nth(pos.line as usize);
        let (Some(line), Some(original)) = (line_of(file.citable()), line_of(&file.text)) else {
            return vec![];
        };
        let Some(cx) = masked_context(pos.line, line, original, pos.character, file.loc.role) else {
            return vec![];
        };
        let loc = &file.loc;
        let own = loc.feature.as_ref();
        let edit = |new_text: String| {
            Some(CompletionTextEdit::Edit(TextEdit {
                range: cx.replace,
                new_text,
            }))
        };

        if cx.is_namespace_prefix() {
            return self
                .sorted_features(&loc.root)
                .into_iter()
                .filter(|f| f.name.starts_with(&cx.prefix))
                .filter_map(|f| {
                    let insert = format!("{}:", self.namespace_for(f)?);
                    Some(CompletionItem {
                        label: insert.clone(),
                        kind: Some(CompletionItemKind::MODULE),
                        detail: Some(f.title.as_deref().unwrap_or(&f.name).to_string()),
                        label_details: label_details.then(|| CompletionItemLabelDetails {
                            detail: None,
                            description: Some(f.name.to_string()),
                        }),
                        filter_text: Some(cx.token.clone()),
                        sort_text: Some(f.name.to_string()),
                        text_edit: edit(insert),
                        ..Default::default()
                    })
                })
                .take(MAX_ITEMS)
                .collect();
        }

        // (feature, key) pairs to offer, each with its insert form.
        let mut picks: Vec<(&Feature, &Key, String)> = Vec::new();
        if let Some(ns) = &cx.namespace {
            let [f] = self.features_named(&loc.root, ns)[..] else {
                return vec![];
            };
            for key in f.defs.keys() {
                let hit = if key.kind == Kind::Entity {
                    // Only names the qualified reference reads back as this
                    // entity: "001:Storage Box" would reference 001:Storage,
                    // and "001:T1000" a task.
                    key.name.starts_with(cx.prefix.as_str())
                        && syntax::key_of_id(&format!("{ns}:{}", key.name)).as_ref() == Some(key)
                } else {
                    cx.prefix.is_empty() || id_matches(&cx.prefix, key, f.spelling(key.kind))
                };
                if hit {
                    picks.push((f, key, format!("{ns}:{}", spell(key, f.spelling(key.kind)))));
                }
            }
        } else {
            for f in self.sorted_features(&loc.root) {
                let mine = own.is_some_and(|d| *d == f.dir);
                if cx.marker && !mine {
                    continue;
                }
                for key in f.defs.keys() {
                    if key.kind == Kind::Entity || (cx.marker && key.kind != Kind::Story) {
                        continue;
                    }
                    let typed = if cx.marker && cx.prefix.is_empty() {
                        "US"
                    } else {
                        &cx.prefix
                    };
                    if !id_matches(typed, key, f.spelling(key.kind)) {
                        continue;
                    }
                    let insert = if mine {
                        spell(key, f.spelling(key.kind))
                    } else {
                        match self.namespace_for(f) {
                            Some(ns) => format!("{ns}:{}", spell(key, f.spelling(key.kind))),
                            None => continue,
                        }
                    };
                    picks.push((f, key, insert));
                }
            }
        }

        // Current feature first, then ids in canonical order, then features
        // by name, then the id itself (US1 before USP1, never hash order); sortText is the rank in that order. Each id comes from
        // every feature before the next id, so a cut list still spans the
        // features (FR-012, research R10).
        let own_first = |f: &Feature| !own.is_some_and(|d| *d == f.dir);
        picks.sort_by_cached_key(|(f, key, _)| (own_first(f), sort_key(key), f.name.clone(), key.name.clone()));
        picks.truncate(MAX_ITEMS);
        let width = picks.len().to_string().len();
        picks
            .into_iter()
            .enumerate()
            .map(|(rank, (f, key, insert))| {
                let defs: Vec<&DefLoc> = f.defs[key].iter().collect();
                let ambiguous = defined_twice(key, &defs);
                let mut line = defs[0].def.text.to_string();
                if ambiguous {
                    line = format!("{line} (defined {} times)", defs.len())
                        .trim_start()
                        .to_string();
                }
                let detail = if label_details {
                    line
                } else {
                    format!("{} · {line}", f.name)
                };
                CompletionItem {
                    label: insert.clone(),
                    kind: Some(CompletionItemKind::REFERENCE),
                    detail: Some(detail),
                    label_details: label_details.then(|| CompletionItemLabelDetails {
                        detail: None,
                        description: Some(f.name.to_string()),
                    }),
                    // Documentation comes on completionItem/resolve (research R8).
                    data: Some(serde_json::json!({ "feature": f.dir.to_string_lossy(), "id": key.display() })),
                    filter_text: Some(cx.token.clone()),
                    sort_text: Some(format!("{rank:0width$}")),
                    text_edit: edit(insert),
                    ..Default::default()
                }
            })
            .collect()
    }

    /// The definitions `query` names, for `workspace/symbol` (spec 004, FR-016):
    /// an id or name, `NAMESPACE:` and one, or a namespace alone for all of a
    /// feature. Exact matches come first, and at most `MAX_ITEMS` are returned.
    pub fn find_symbols(&self, query: &str) -> Vec<Symbol> {
        let query = query.trim();
        let (ns, typed) = match query.split_once(':') {
            Some((ns, rest)) => (Some(ns), rest.trim()),
            None if NAMESPACE.is_match(query) => (Some(query), ""),
            None => (None, query),
        };
        let mut found = Vec::new();
        for f in self.features.values().filter(|f| ns.is_none_or(|ns| f.is_named(ns))) {
            for (key, defs) in &f.defs {
                if let Some(rank) = symbol_rank(typed, key, f.spelling(key.kind)) {
                    found.extend(defs.iter().map(|d| (rank, f, d)));
                }
            }
        }
        found.sort_by_cached_key(|(rank, f, d)| {
            let key = &d.def.key;
            let place = (f.name.clone(), key.name.clone(), d.path.clone(), d.def.range.start.line);
            (*rank, f.root.clone(), sort_key(key), place)
        });
        found.truncate(MAX_ITEMS);
        found
            .into_iter()
            .map(|(_, f, d)| Symbol {
                name: self.qualified_id(d),
                kind: d.def.key.kind,
                feature: f.name.to_string(),
                path: d.path.clone(),
                range: d.def.range,
            })
            .collect()
    }

    /// Fills in an entity item's documentation from its `data`: the hover
    /// text for the definition it inserts (research R8).
    pub fn completion_resolve(&self, mut item: CompletionItem) -> CompletionItem {
        let found = item.data.as_ref().and_then(|d| {
            let f = self.feature_at(d["feature"].as_str()?)?;
            let id = d["id"].as_str()?;
            let key = syntax::key_of_id(id).unwrap_or_else(|| Key::new(Kind::Entity, id));
            let defs: Vec<&DefLoc> = f.defs.get(&key)?.iter().collect();
            Some(self.defs_text(&defs, defined_twice(&key, &defs), &f.root))
        });
        if let Some(value) = found {
            item.documentation = Some(Documentation::MarkupContent(MarkupContent {
                kind: MarkupKind::Markdown,
                value,
            }));
        }
        item
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feature_numbers_need_three_digits_and_a_dash() {
        assert_eq!(feature_number("001-photo"), Some(1));
        assert_eq!(feature_number("20260101-120000-x"), Some(20260101));
        assert_eq!(feature_number("12-short"), None);
        assert_eq!(feature_number("1234abc"), None);
        assert_eq!(feature_number("amr"), None);
    }

    #[test]
    fn roles_follow_the_template_file_names() {
        let role = |p: &str| classify(Path::new(p)).map(|l| (l.role, l.feature.is_some()));
        assert_eq!(role("/r/specs/001-a/spec.md"), Some((FileRole::Spec, true)));
        assert_eq!(
            role("/r/specs/001-a/checklists/ux.md"),
            Some((FileRole::Checklist, true))
        );
        assert_eq!(role("/r/specs/001-a/contracts/api.md"), Some((FileRole::Other, true)));
        assert_eq!(role("/r/specs/001-a/contracts/spec.md"), Some((FileRole::Other, true)));
        assert_eq!(role("/r/specs/README.md"), Some((FileRole::Other, false)));
        assert_eq!(role("/r/docs/spec.md"), None);
        assert_eq!(role("/r/specs/001-a/spec.txt"), None);
    }

    #[test]
    fn removing_a_file_drops_its_definitions() {
        let mut ws = Workspace::new();
        let spec = Path::new("/r/specs/001-a/spec.md");
        let tasks = Path::new("/r/specs/001-a/tasks.md");
        ws.update(spec, "- **FR-001**: x\n");
        ws.update(tasks, "- [ ] T001 implements FR-001\n");
        assert!(ws.diagnostics(tasks).is_empty());
        ws.remove(spec);
        assert_eq!(ws.diagnostics(tasks).len(), 1);
        ws.remove(tasks);
        assert_eq!(ws.file_count(), 0);
        assert_eq!(ws.features().count(), 0);
    }

    #[test]
    fn replacing_a_file_replaces_its_definitions() {
        let mut ws = Workspace::new();
        let spec = Path::new("/r/specs/001-a/spec.md");
        let tasks = Path::new("/r/specs/001-a/tasks.md");
        ws.update(tasks, "- [ ] T001 implements FR-001 and FR-002\n");
        ws.update(spec, "- **FR-001**: x\n");
        ws.update(spec, "- **FR-002**: y\n");
        let msgs: Vec<_> = ws.diagnostics(tasks).into_iter().map(|d| d.message).collect();
        assert_eq!(msgs, ["FR-001 is not defined in 001-a"]);
    }

    fn ws(files: &[(&str, &str)]) -> Workspace {
        let mut ws = Workspace::new();
        for (p, t) in files {
            ws.update(Path::new(p), t);
            assert!(ws.loc(Path::new(p)).is_some(), "{p} not indexed");
        }
        ws
    }

    fn at(line: u32, ch: u32) -> Position {
        Position::new(line, ch)
    }

    #[test]
    fn references_include_ranges_that_cover_the_id() {
        let ws = ws(&[
            (
                "/r/specs/001-a/spec.md",
                "- **FR-001**: a\n- **FR-002**: b\n- **FR-004**: d\n",
            ),
            ("/r/specs/001-a/plan.md", "Covers FR-001 to FR-004.\n"),
            ("/r/specs/002-b/spec.md", "- **FR-002**: other\n"),
            (
                "/r/specs/002-b/plan.md",
                "001:FR-001 to 001:FR-004, and FR-001 to FR-004\n",
            ),
        ]);
        let spec = Path::new("/r/specs/001-a/spec.md");
        let got: Vec<_> = ws
            .references(spec, at(1, 5), false)
            .into_iter()
            .map(|(p, r)| (p.to_str().unwrap().to_string(), r.start.character, r.end.character))
            .collect();
        assert_eq!(
            got,
            [
                ("/r/specs/001-a/plan.md".to_string(), 7, 23),
                ("/r/specs/002-b/plan.md".to_string(), 0, 24)
            ]
        );
        // FR-003 is a gap, which a range may have.
        assert!(ws.diagnostics(Path::new("/r/specs/001-a/plan.md")).is_empty());
        // Between the ends there is no id to hover on.
        assert!(ws.hover(Path::new("/r/specs/001-a/plan.md"), at(0, 14)).is_none());
    }

    #[test]
    fn entity_names_match_whole_words_to_the_line_end() {
        let ws = ws(&[
            ("/r/specs/001-a/spec.md", "### Key Entities\n- **Album**: x\n"),
            ("/r/specs/001-a/plan.md", "Albums and AlbumX are not, but Album\n"),
        ]);
        let refs: Vec<_> = ws
            .refs(Path::new("/r/specs/001-a/plan.md"))
            .map(|r| r.range.start.character)
            .collect();
        assert_eq!(refs, [31]);
    }

    #[test]
    fn same_id_in_two_files_of_a_feature_is_ambiguous() {
        let ws = ws(&[
            ("/r/specs/001-a/spec.md", "- **FR-001**: a\n"),
            ("/r/specs/001-a/extra.spec.md", "- **FR-001**: b\n"),
            ("/r/specs/001-a/plan.md", "FR-001\n"),
        ]);
        let d = ws.diagnostics(Path::new("/r/specs/001-a/plan.md"));
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].severity, Some(DiagnosticSeverity::WARNING));
        assert!(d[0].message.starts_with("FR-001 has 2 definitions"), "{}", d[0].message);
    }

    #[test]
    fn severities_and_source_are_stable() {
        let ws = ws(&[
            ("/r/specs/001-a/spec.md", "- **FR-001**: a\n"),
            ("/r/specs/001-a/tasks.md", "- [ ] T001 [US9] FR-002 and 099:FR-001\n"),
        ]);
        let got: Vec<_> = ws
            .diagnostics(Path::new("/r/specs/001-a/tasks.md"))
            .into_iter()
            .map(|d| (d.code, d.severity.unwrap(), d.source.unwrap()))
            .collect();
        let code = |c: &str| Some(NumberOrString::String(c.into()));
        assert_eq!(
            got,
            [
                (
                    code("undefined-parent"),
                    DiagnosticSeverity::ERROR,
                    "speckit-ls".to_string()
                ),
                (code("undefined"), DiagnosticSeverity::WARNING, "speckit-ls".to_string()),
                (
                    code("undefined-parent"),
                    DiagnosticSeverity::ERROR,
                    "speckit-ls".to_string()
                ),
            ]
        );
    }

    #[test]
    fn root_level_files_only_report_what_they_can_know() {
        let ws = ws(&[
            ("/r/specs/001-a/spec.md", "- **FR-001**: a\n"),
            ("/r/specs/002-b/spec.md", "- **FR-001**: b\n- **FR-002**: c\n"),
            ("/r/specs/README.md", "FR-777 FR-002 FR-001 001:FR-777\n"),
        ]);
        let readme = Path::new("/r/specs/README.md");
        let codes: Vec<_> = ws
            .diagnostics(readme)
            .into_iter()
            .map(|d| (d.range.start.character, d.message))
            .collect();
        // FR-777 is nowhere: unknowable, so silent. FR-002 resolves. FR-001 is
        // in two features. 001:FR-777 names its feature, so it is undefined.
        assert_eq!(codes.len(), 2, "{codes:?}");
        assert_eq!(codes[0].0, 14);
        assert!(codes[1].1.contains("FR-777 is not defined in 001-a"));
        assert_eq!(ws.definition(readme, at(0, 8)).len(), 1);
    }

    #[test]
    fn references_stay_within_the_target_feature() {
        let ws = ws(&[
            ("/r/specs/001-a/spec.md", "- **FR-001**: a\n"),
            ("/r/specs/001-a/plan.md", "FR-001 002:FR-001 099:FR-001\n"),
            ("/r/specs/002-b/spec.md", "- **FR-001**: b\nFR-001\n"),
        ]);
        let refs = ws.references(Path::new("/r/specs/001-a/spec.md"), at(0, 5), false);
        let got: Vec<_> = refs
            .iter()
            .map(|(p, r)| (p.to_str().unwrap(), r.start.character))
            .collect();
        assert_eq!(got, [("/r/specs/001-a/plan.md", 0)]);
    }

    #[test]
    fn references_of_an_undefined_id_list_its_other_uses() {
        let ws = ws(&[
            ("/r/specs/001-a/spec.md", "- **FR-001**: a\n"),
            ("/r/specs/001-a/plan.md", "FR-009\n"),
            ("/r/specs/001-a/tasks.md", "- [ ] T001 FR-009\n"),
        ]);
        let refs = ws.references(Path::new("/r/specs/001-a/plan.md"), at(0, 1), true);
        assert_eq!(refs.len(), 2);
    }

    #[test]
    fn namespace_definition_prefers_spec_md() {
        let ws = ws(&[
            ("/r/specs/001-a/checklists/a.md", "- [ ] CHK001 x\n"),
            ("/r/specs/001-a/spec.md", "- **FR-001**: a\n"),
            ("/r/specs/002-b/plan.md", "001:FR-001\n"),
        ]);
        let d = ws.definition(Path::new("/r/specs/002-b/plan.md"), at(0, 1));
        assert_eq!(d, [(PathBuf::from("/r/specs/001-a/spec.md"), Range::default())]);
    }

    #[test]
    fn hover_on_a_duplicate_definition_shows_that_definition() {
        let ws = ws(&[("/r/specs/001-a/spec.md", "- **FR-001**: first\n- **FR-001**: second\n")]);
        let (text, _) = ws.hover(Path::new("/r/specs/001-a/spec.md"), at(1, 5)).unwrap();
        assert!(text.contains("second") && !text.contains("first"), "{text}");
    }

    #[test]
    fn hover_on_namespaces_and_definitions() {
        let ws = ws(&[
            (
                "/r/specs/001-a/spec.md",
                "# Feature Specification: Albums\n- **FR-001**: Group photos\n",
            ),
            ("/r/specs/001-a/plan.md", "099:FR-001 001:FR-001\n"),
        ]);
        let plan = Path::new("/r/specs/001-a/plan.md");
        assert_eq!(
            ws.hover(plan, at(0, 1)).unwrap().0,
            "No feature `099` in this specs root"
        );
        assert_eq!(ws.hover(plan, at(0, 12)).unwrap().0, "**Feature** `001-a` (Albums)");
        let (text, range) = ws.hover(Path::new("/r/specs/001-a/spec.md"), at(1, 5)).unwrap();
        assert!(
            text.contains("Group photos") && text.contains("001-a (Albums)"),
            "{text}"
        );
        assert_eq!((range.start.character, range.end.character), (4, 10));
    }

    #[test]
    fn completion_puts_the_feature_in_label_details_when_supported() {
        let ws = ws(&[
            (
                "/r/specs/001-a/spec.md",
                "# Feature Specification: A\n- **FR-001**: Do A\n",
            ),
            ("/r/specs/002-b/spec.md", "# Feature Specification: B\nsee FR-0\n"),
        ]);
        let items = ws.completion(Path::new("/r/specs/002-b/spec.md"), at(1, 8), true);
        assert_eq!(items.len(), 1);
        let i = &items[0];
        assert_eq!(i.label, "001:FR-001");
        assert_eq!(i.detail.as_deref(), Some("Do A"));
        assert_eq!(
            i.label_details.as_ref().and_then(|d| d.description.as_deref()),
            Some("001-a")
        );
    }

    #[test]
    fn completion_skips_features_no_namespace_can_name() {
        let ws = ws(&[
            ("/r/specs/amr/spec.md", "- **FR-001**: Unnumbered\n"),
            ("/r/specs/002-b/spec.md", "see FR-00\n"),
        ]);
        assert!(
            ws.completion(Path::new("/r/specs/002-b/spec.md"), at(0, 9), true)
                .is_empty()
        );
        // Inside its own feature the bare id names it.
        let own = ws.completion(Path::new("/r/specs/amr/spec.md"), at(0, 6), true);
        assert_eq!(own.iter().map(|i| i.label.as_str()).collect::<Vec<_>>(), ["FR-001"]);
    }

    /// Labels offered at each position of one document, sorted.
    fn labels_at(ws: &Workspace, doc: &str, line: u32, col: u32) -> Vec<String> {
        let mut v: Vec<String> = ws
            .completion(Path::new(doc), at(line, col), true)
            .into_iter()
            .map(|i| i.label)
            .collect();
        v.sort();
        v
    }

    #[test]
    fn completion_matches_typed_zeros_against_story_ids() {
        let ws = ws(&[
            (
                "/r/specs/001-a/spec.md",
                "### User Story 1 - One\n### User Story 12 - Twelve\n### User Story P1 - Top\n",
            ),
            ("/r/specs/002-b/spec.md", "see US-00\nsee US0\nsee US-001\nsee US1\n"),
        ]);
        let doc = "/r/specs/002-b/spec.md";
        // With no spelling to go by, story numbers pad to three digits, so
        // US-00 reaches US1 the way FR-00 reaches FR-001 (research R4).
        assert_eq!(labels_at(&ws, doc, 0, 9), ["001:US1"]);
        assert_eq!(labels_at(&ws, doc, 1, 7), ["001:US1", "001:US12"]);
        // Typed zeros mean the padded spelling: US-001 is not a prefix of US12.
        assert_eq!(labels_at(&ws, doc, 2, 10), ["001:US1"]);
        // Without a leading zero the value rule applies: 1 is a prefix of 12.
        assert_eq!(labels_at(&ws, doc, 3, 7), ["001:US1", "001:US12"]);
    }

    #[test]
    fn completion_matches_a_padded_id_only_against_itself() {
        let ws = ws(&[
            ("/r/specs/001-a/spec.md", "- **FR-001**: One\n- **FR-012**: Twelve\n"),
            ("/r/specs/002-b/spec.md", "see FR-001\nsee FR-1\n"),
        ]);
        let doc = "/r/specs/002-b/spec.md";
        assert_eq!(labels_at(&ws, doc, 0, 10), ["001:FR-001"]);
        assert_eq!(labels_at(&ws, doc, 1, 8), ["001:FR-001", "001:FR-012"]);
    }

    #[test]
    fn completion_uses_each_features_own_spelling() {
        let ws = ws(&[
            (
                "/r/specs/001-a/spec.md",
                "- **FR-01301**: Wide\n- **FR-01302**: Wider\n",
            ),
            ("/r/specs/002-b/spec.md", "- **FR-1**: One\n- **FR-12**: Twelve\n"),
            ("/r/specs/003-c/spec.md", "### User Story 1 - One\n"),
            ("/r/specs/003-c/tasks.md", "- [ ] T001 [US-001] Do it, as US-001 says\n"),
            (
                "/r/specs/004-d/spec.md",
                "see 001:FR-013\nsee 002:FR-1\nsee 003:US-0\nsee FR-001\n",
            ),
        ]);
        let doc = "/r/specs/004-d/spec.md";
        // traderX-style five digits: typed 013 is the start of 01301.
        assert_eq!(labels_at(&ws, doc, 0, 14), ["001:FR-01301", "001:FR-01302"]);
        // openelis-style one digit is inserted as written.
        assert_eq!(labels_at(&ws, doc, 1, 12), ["002:FR-1", "002:FR-12"]);
        // Stories cited US-001 are inserted that way.
        assert_eq!(labels_at(&ws, doc, 2, 12), ["003:US-001"]);
        // FR-001 is FR-1 by value, but not the start of FR-01301 or FR-12.
        assert_eq!(labels_at(&ws, doc, 3, 10), ["002:FR-1"]);
    }

    #[test]
    fn completion_keeps_200_items_with_each_id_across_features_first() {
        let many: String = (1..=250).map(|n| format!("- **FR-{n:03}**: Big {n}\n")).collect();
        let ws = ws(&[
            ("/r/specs/001-a/spec.md", &many),
            (
                "/r/specs/002-b/spec.md",
                "- **FR-001**: Small one\n- **FR-002**: Small two\n",
            ),
            ("/r/specs/003-c/spec.md", "- **FR-007**: Own\nsee FR-\n"),
        ]);
        let mut items = ws.completion(Path::new("/r/specs/003-c/spec.md"), at(1, 7), true);
        // 253 match; the first 200 in sortText order are kept (FR-012).
        assert_eq!(items.len(), 200);
        items.sort_by(|a, b| a.sort_text.cmp(&b.sort_text));
        let labels: Vec<&str> = items.iter().map(|i| i.label.as_str()).collect();
        assert_eq!(
            labels[..5],
            ["FR-007", "001:FR-001", "002:FR-001", "001:FR-002", "002:FR-002"]
        );
        // Feature by feature, 001's 250 would have pushed 002 out.
        assert!(labels.contains(&"002:FR-002"));
    }

    #[test]
    fn completion_skips_entities_a_qualified_reference_cannot_spell() {
        let ws = ws(&[
            (
                "/r/specs/001-a/spec.md",
                "### Key Entities\n\n- **Storage Box**: Holds samples\n- **Sample**: One tube\n",
            ),
            ("/r/specs/002-b/spec.md", "see 001:\nsee 001:S\n"),
        ]);
        let labels = |line, col| -> Vec<String> {
            ws.completion(Path::new("/r/specs/002-b/spec.md"), at(line, col), true)
                .into_iter()
                .map(|i| i.label)
                .collect()
        };
        // "001:Storage Box" would read as 001:Storage: only one word can follow.
        assert_eq!(labels(0, 8), ["001:Sample"]);
        assert_eq!(labels(1, 9), ["001:Sample"]);
    }

    #[test]
    fn completion_offers_no_entity_a_qualified_reference_reads_as_an_id() {
        let ws = ws(&[
            (
                "/r/specs/001-a/spec.md",
                "### Key Entities\n\n- **US2**: A unit\n- **Sample**: One tube\n",
            ),
            ("/r/specs/002-b/spec.md", "see 001:\n"),
        ]);
        // "001:US2" references story 2, not the entity.
        assert_eq!(labels_at(&ws, "/r/specs/002-b/spec.md", 0, 8), ["001:Sample"]);
    }

    #[test]
    fn completion_matches_a_story_suffix_typed_in_lower_case() {
        let ws = ws(&[
            (
                "/r/specs/001-a/spec.md",
                "### User Story 1a - One\n### User Story 2 - Two\n",
            ),
            ("/r/specs/001-a/tasks.md", "- [ ] T001 [US1a] Do it\n"),
            ("/r/specs/002-b/spec.md", "see US1a\n"),
        ]);
        assert_eq!(labels_at(&ws, "/r/specs/002-b/spec.md", 0, 8), ["001:US1A"]);
        assert_eq!(labels_at(&ws, "/r/specs/001-a/tasks.md", 0, 16), ["US1A"]);
    }

    #[test]
    fn completion_in_front_of_a_parallel_marker_keeps_it() {
        let ws = ws(&[
            ("/r/specs/001-a/spec.md", "### User Story 1 - One\n"),
            ("/r/specs/001-a/tasks.md", "- [ ] T001 [P] [US1] Do it\n"),
        ]);
        let items = ws.completion(Path::new("/r/specs/001-a/tasks.md"), at(0, 12), true);
        let Some(CompletionTextEdit::Edit(edit)) = &items[0].text_edit else {
            panic!("no edit: {items:?}");
        };
        // Accepting inserts before the P instead of replacing it.
        assert_eq!((edit.range.start, edit.range.end), (at(0, 12), at(0, 12)));
    }

    #[test]
    fn completion_orders_ids_that_differ_only_by_priority() {
        let ws = ws(&[
            (
                "/r/specs/001-a/spec.md",
                "### User Story P1 - Top\n### User Story 1 - One\n",
            ),
            ("/r/specs/002-b/spec.md", "see US\n"),
        ]);
        let mut items = ws.completion(Path::new("/r/specs/002-b/spec.md"), at(0, 6), true);
        items.sort_by(|a, b| a.sort_text.cmp(&b.sort_text));
        let labels: Vec<&str> = items.iter().map(|i| i.label.as_str()).collect();
        assert_eq!(labels, ["001:US1", "001:USP1"]);
    }

    #[cfg(unix)]
    #[test]
    fn completion_resolves_items_of_a_feature_whose_path_is_not_utf8() {
        use std::os::unix::ffi::OsStrExt;
        let spec = std::path::PathBuf::from(std::ffi::OsStr::from_bytes(b"/r\xe9/specs/001-a/spec.md"));
        let doc = std::path::PathBuf::from(std::ffi::OsStr::from_bytes(b"/r\xe9/specs/002-b/spec.md"));
        let mut ws = Workspace::new();
        ws.update(&spec, "- **FR-001**: One thing\n");
        ws.update(&doc, "see FR-0\n");
        let items = ws.completion(&doc, at(0, 8), true);
        assert_eq!(items.len(), 1);
        let item = ws.completion_resolve(items.into_iter().next().unwrap());
        assert!(item.documentation.is_some(), "{item:?}");
    }
}
