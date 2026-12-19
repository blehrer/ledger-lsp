//! The workspace index: `specs/` roots, features, and reference resolution.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use aho_corasick::{AhoCorasick, MatchKind};
use tower_lsp::lsp_types::{Diagnostic, DiagnosticSeverity, NumberOrString, Position, Range};

use crate::syntax::{self, Def, FileRole, Key, Kind, Parsed, Ref, Role};
use crate::text;

/// Where a file sits: its `specs/` root and, if inside one, its feature.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Loc {
    pub root: Arc<Path>,
    pub feature: Option<Arc<Path>>,
    pub role: FileRole,
}

struct File {
    text: Arc<str>,
    loc: Loc,
    parsed: Parsed,
    /// Bare key-entity names found in prose, against the feature's entities.
    entity_refs: Vec<Ref>,
}

pub struct Feature {
    pub dir: Arc<Path>,
    pub root: Arc<Path>,
    pub name: Box<str>,
    /// Leading feature number, if the directory name has one.
    pub number: Option<u64>,
    pub title: Option<Box<str>>,
    files: BTreeSet<PathBuf>,
    defs: HashMap<Key, Vec<DefLoc>>,
    entities: Option<(Vec<Box<str>>, AhoCorasick)>,
}

#[derive(Clone, Debug)]
pub struct DefLoc {
    pub path: PathBuf,
    pub feature: Arc<Path>,
    pub def: Def,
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
}

#[derive(Default)]
pub struct Workspace {
    files: HashMap<PathBuf, File>,
    features: HashMap<Arc<Path>, Feature>,
}

/// Number of a feature directory name: three or more leading digits, then `-` or the end.
pub fn feature_number(name: &str) -> Option<u64> {
    let digits = name.bytes().take_while(u8::is_ascii_digit).count();
    let rest = &name[digits..];
    (digits >= 3 && (rest.is_empty() || rest.starts_with('-'))).then(|| name[..digits].parse().ok())?
}

pub fn classify(path: &Path) -> Option<Loc> {
    if path.extension().is_none_or(|e| e != "md") {
        return None;
    }
    let ancestors = path.ancestors().skip(1);
    let mut below: Option<&Path> = None;
    for dir in ancestors {
        if dir.file_name().is_some_and(|n| n == "specs") {
            let root: Arc<Path> = dir.into();
            let Some(child) = below else {
                return Some(Loc {
                    root,
                    feature: None,
                    role: FileRole::Other,
                });
            };
            // Any directory directly under specs/ is a feature; most are
            // numbered, some use other names (`OGC-68-...`, `amr`).
            let rel = path.strip_prefix(child).ok()?;
            let parts: Vec<_> = rel.components().collect();
            let role = match parts.as_slice() {
                [f] => syntax::file_role(f.as_os_str().to_str()?),
                [d, _] if d.as_os_str() == "checklists" => FileRole::Checklist,
                _ => FileRole::Other,
            };
            return Some(Loc {
                root,
                feature: Some(child.into()),
                role,
            });
        }
        below = Some(dir);
    }
    None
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

    /// Indexes `text` as the contents of `path`. Returns false if the path is
    /// not a SpecKit document.
    pub fn update(&mut self, path: &Path, text: &str) -> bool {
        let Some(loc) = classify(path) else { return false };
        let parsed = syntax::parse(text, loc.role);
        self.detach(path);
        let feature = loc.feature.clone();
        self.files.insert(
            path.to_path_buf(),
            File {
                text: text.into(),
                loc: loc.clone(),
                parsed,
                entity_refs: Vec::new(),
            },
        );
        if let Some(dir) = feature {
            let f = self.features.entry(dir.clone()).or_insert_with(|| {
                let name: Box<str> = dir.file_name().and_then(|n| n.to_str()).unwrap_or_default().into();
                Feature {
                    number: feature_number(&name),
                    name,
                    dir: dir.clone(),
                    root: loc.root.clone(),
                    title: None,
                    files: BTreeSet::new(),
                    defs: HashMap::new(),
                    entities: None,
                }
            });
            f.files.insert(path.to_path_buf());
            self.rebuild_feature(&dir, Some(path));
        }
        true
    }

    pub fn remove(&mut self, path: &Path) {
        if let Some(dir) = self.detach(path) {
            if self.features.get(&dir).is_some_and(|f| f.files.is_empty()) {
                self.features.remove(&dir);
            } else {
                self.rebuild_feature(&dir, None);
            }
        }
    }

    fn detach(&mut self, path: &Path) -> Option<Arc<Path>> {
        let old = self.files.remove(path)?;
        let dir = old.loc.feature?;
        if let Some(f) = self.features.get_mut(&dir) {
            f.files.remove(path);
        }
        Some(dir)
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
            (true, _) => feature.files.iter().cloned().collect(),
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
            .and_then(|d| self.features[d].entities.as_ref())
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
        for (no, line) in text::lines(&file.text).enumerate() {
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
                let range = text::range(no, line, s, e);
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
        self.defs(path).find(|d| text::contains(&d.range, pos)).map(Hit::Def)
    }

    pub fn features_named<'a>(&'a self, root: &Path, ns: &str) -> Vec<&'a Feature> {
        let number = ns
            .bytes()
            .all(|b| b.is_ascii_digit())
            .then(|| ns.parse::<u64>().ok())
            .flatten();
        let mut v: Vec<_> = self
            .features
            .values()
            .filter(|f| &*f.root == root && (number.map_or(&*f.name == ns, |n| f.number == Some(n))))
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
    fn symbols(res: &Resolution, key: &Key) -> BTreeSet<(Arc<Path>, Key)> {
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

    fn spec_md(&self, f: &Feature) -> Option<PathBuf> {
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
            _ => BTreeSet::new(),
        };
        if targets.is_empty() {
            return vec![];
        }
        let mut out = Vec::new();
        if include_declaration {
            for (dir, key) in &targets {
                if let Some(defs) = self.features.get(dir).and_then(|f| f.defs.get(key)) {
                    out.extend(defs.iter().map(|d| (d.path.clone(), d.def.range)));
                }
            }
        }
        let kinds: BTreeSet<&Key> = targets.iter().map(|(_, k)| k).collect();
        for p in self.paths_in_root(&loc.root) {
            for r in self.refs(p) {
                if kinds.contains(&r.key) && !Self::symbols(&self.resolve(p, r), &r.key).is_disjoint(&targets) {
                    out.push((p.to_path_buf(), r.range));
                }
            }
        }
        out.sort_by(|a, b| {
            (&a.0, a.1.start.line, a.1.start.character).cmp(&(&b.0, b.1.start.line, b.1.start.character))
        });
        out.dedup();
        out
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
        };
        let id = r.key.display();
        let text = match res {
            Resolution::Resolved(d) => d
                .iter()
                .map(|d| self.describe(d, &loc.root))
                .collect::<Vec<_>>()
                .join("\n\n---\n\n"),
            Resolution::AmbiguousDefinition(d) => format!(
                "`{id}` is ambiguous:\n\n{}",
                d.iter()
                    .map(|d| self.describe(d, &loc.root))
                    .collect::<Vec<_>>()
                    .join("\n\n---\n\n")
            ),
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
            source: Some("ledger".into()),
            message,
            ..Default::default()
        };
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
                    DiagnosticSeverity::WARNING,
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
            assert!(ws.update(Path::new(p), t), "{p} not indexed");
        }
        ws
    }

    fn at(line: u32, ch: u32) -> Position {
        Position::new(line, ch)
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
                    "ledger".to_string()
                ),
                (code("undefined"), DiagnosticSeverity::WARNING, "ledger".to_string()),
                (
                    code("undefined-parent"),
                    DiagnosticSeverity::ERROR,
                    "ledger".to_string()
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
}
