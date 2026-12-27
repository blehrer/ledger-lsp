//! The citation walk (spec 005): the items that cite an entity, a feature or a
//! contract, and what it cites, one step at a time or several.
//!
//! The citations are the ones find-references gives. This module only says
//! which item each one belongs to, from an outline of the file that is
//! computed for the request and dropped with it (research R3, R4).

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::lsp::{Position, Range};
use crate::syntax::{self, FileRole, Outline};
use crate::text;
use crate::workspace::{Citation, DefLoc, EntityId, Feature, Hit, Workspace};

/// How much of an entity's text its name holds, in characters.
const NAME_TEXT: usize = 80;

/// What an [`Item`] is (data-model.md, Item).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Node {
    Entity(EntityId),
    /// A whole feature, by its directory. Only a start.
    Feature(Arc<Path>),
    /// A whole contract, by its path (spec 008).
    Contract(PathBuf),
    /// A heading of a document, or a document's text above its first one.
    Section,
    Code,
}

/// One node of the walk.
#[derive(Clone, Debug)]
pub struct Item {
    pub node: Node,
    /// Enough to identify the item alone: some clients show nothing else.
    pub name: String,
    pub detail: String,
    pub path: PathBuf,
    /// All of the item's text.
    pub range: Range,
    /// Its id or heading.
    pub selection: Range,
}

/// An item one step away, and the citations between it and the last one.
pub struct Step {
    pub item: Item,
    /// The places where one of the two cites the other; never empty.
    pub citations: Vec<(PathBuf, Range)>,
    /// Every citation matches more definitions than one.
    pub ambiguous: bool,
}

/// A file as the walk sees it: its real definitions, and its outline.
pub(crate) struct Page<'a> {
    path: &'a Path,
    lines: Vec<&'a str>,
    defs: Vec<&'a DefLoc>,
    outline: Outline,
}

impl<'a> Page<'a> {
    pub(crate) fn new(ws: &'a Workspace, path: &'a Path) -> Option<Self> {
        let text = ws.text(path)?;
        let feature = ws.loc(path)?.feature.as_ref();
        // `Workspace::defs` also has headings that turned out to define nothing.
        let real = |d: &syntax::Def| {
            let known = ws.defs_of(feature?, &d.key);
            known.iter().find(|k| k.path == path && k.def.range == d.range)
        };
        let defs: Vec<&DefLoc> = ws.defs(path).filter_map(real).collect();
        let starts: Vec<u32> = defs.iter().map(|d| d.def.range.start.line).collect();
        Some(Page {
            path,
            lines: text::lines(text).collect(),
            // A code file is one item, whatever its lines look like.
            outline: match ws.loc(path)?.role {
                FileRole::Code(_) => Outline::default(),
                _ => syntax::outline(text, &starts),
            },
            defs,
        })
    }

    /// The innermost definition whose text covers `line` (FR-004): of those
    /// that do, the last to start, since their texts are nested or apart.
    fn entity_at(&self, line: u32) -> Option<&'a DefLoc> {
        let mut covering = self.defs.iter().zip(&self.outline.ends).rev();
        let found = covering.find(|(d, end)| d.def.range.start.line <= line && line < **end);
        found.map(|(d, _)| *d)
    }

    /// The line on which the item that contains `line` starts: its definition,
    /// else the heading above it, else the top of the file.
    pub(crate) fn item_line(&self, line: u32) -> u32 {
        if let Some(d) = self.entity_at(line) {
            return d.def.range.start.line;
        }
        let next = self.outline.headings.partition_point(|h| h.line <= line);
        next.checked_sub(1).map_or(0, |i| self.outline.headings[i].line)
    }

    /// Whole lines, from `start` up to `end`.
    fn lines_range(&self, start: u32, end: u32) -> Range {
        let last = end.max(start + 1) - 1;
        let line = self.lines.get(last as usize).unwrap_or(&"");
        Range::new(
            Position::new(start, 0),
            Position::new(last, text::utf16_col(line, line.len())),
        )
    }

    /// The line of the document's title.
    fn title(&self) -> Option<u32> {
        self.outline.headings.iter().find(|h| h.level == 1).map(|h| h.line)
    }

    fn extent(&self, d: &DefLoc) -> Range {
        let at = self.defs.iter().position(|x| x.def.range == d.def.range);
        let start = d.def.range.start.line;
        self.lines_range(start, at.map_or(start + 1, |i| self.outline.ends[i]))
    }
}

/// Builds items, reading each file once per request.
pub(crate) struct Items<'a> {
    pub(crate) ws: &'a Workspace,
    pages: HashMap<&'a Path, Page<'a>>,
}

impl<'a> Items<'a> {
    pub(crate) fn new(ws: &'a Workspace) -> Self {
        Items {
            ws,
            pages: HashMap::new(),
        }
    }

    fn page(&mut self, path: &Path) -> Option<&Page<'a>> {
        let path = self.ws.indexed(path)?;
        if !self.pages.contains_key(path) {
            self.pages.insert(path, Page::new(self.ws, path)?);
        }
        self.pages.get(path)
    }

    /// The line on which the item that contains `line` starts. `None` in code.
    pub(crate) fn item_line(&mut self, path: &Path, line: u32) -> Option<u32> {
        if matches!(self.ws.loc(path)?.role, FileRole::Code(_)) {
            return None;
        }
        Some(self.page(path)?.item_line(line))
    }

    /// Whether the item that contains `line` is an entity.
    pub(crate) fn is_entity(&mut self, path: &Path, line: u32) -> bool {
        self.page(path).is_some_and(|p| p.entity_at(line).is_some())
    }

    /// The text of line `no`.
    pub(crate) fn line(&mut self, path: &Path, no: u32) -> &'a str {
        let line = self.page(path).and_then(|p| p.lines.get(no as usize));
        line.copied().unwrap_or("")
    }

    /// The text of the entity defined on line `start`, without the entities in it.
    pub(crate) fn lines_of(&mut self, path: &Path, start: u32) -> Vec<&'a str> {
        let Some(page) = self.page(path) else { return vec![] };
        let Some(d) = page.entity_at(start) else { return vec![] };
        let own = page.extent(d);
        let lines = (own.start.line..=own.end.line).filter(|&l| page.item_line(l) == start);
        lines.filter_map(|l| page.lines.get(l as usize).copied()).collect()
    }

    fn entity(&mut self, d: &DefLoc) -> Option<Item> {
        let range = self.page(&d.path)?.extent(d);
        let mut name = self.ws.qualified_id(d);
        let text = d.def.text.trim();
        if !text.is_empty() {
            name.push(' ');
            name.extend(text.chars().take(NAME_TEXT));
            if text.chars().count() > NAME_TEXT {
                name.push('…');
            }
        }
        let feature = d.feature.file_name().unwrap_or_default().to_string_lossy();
        Some(Item {
            node: Node::Entity((d.feature.clone(), d.def.key.clone())),
            name,
            detail: format!("{} · {feature}", d.def.key.kind.label()),
            path: d.path.clone(),
            range,
            selection: d.def.range,
        })
    }

    /// A whole feature, at the title of its spec (research R6).
    fn feature(&mut self, f: &Feature) -> Option<Item> {
        let path = self.ws.spec_md(f)?;
        let page = self.page(&path)?;
        let line = page.title().unwrap_or(0);
        let mut name = f.name.to_string();
        if let Some(title) = &f.title {
            name.push(' ');
            name.push_str(title);
        }
        Some(Item {
            node: Node::Feature(f.dir.clone()),
            name,
            detail: "Feature".into(),
            range: page.lines_range(0, page.lines.len() as u32),
            selection: page.lines_range(line, line + 1),
            path,
        })
    }

    /// The entity whose text holds `line`, or the feature if `line` is the
    /// title of its spec, or the contract if it is the title of one.
    fn defined_at(&mut self, path: &Path, line: u32) -> Option<Item> {
        let page = self.page(path)?;
        if let Some(d) = page.entity_at(line) {
            return self.entity(d);
        }
        if page.title() != Some(line) {
            return None;
        }
        if let Some(contract) = self.contract(path) {
            return Some(contract);
        }
        let loc = self.ws.loc(path).filter(|l| l.role == FileRole::Spec)?;
        self.feature(self.ws.feature_at(&loc.feature.as_ref()?.to_string_lossy())?)
    }

    /// A whole contract (008:FR-007). The index may not hold its text.
    fn contract(&mut self, path: &Path) -> Option<Item> {
        let (path, contract) = self.ws.contract(path)?;
        let feature = contract.feature.as_deref();
        let mut name = self.file_name(path, feature, &contract.top);
        let (mut range, mut selection) = (Range::default(), Range::default());
        if let Some(page) = self.page(path) {
            range = page.lines_range(0, page.lines.len() as u32);
            if let Some(h) = page.outline.headings.iter().find(|h| h.level == 1) {
                name.push_str(&format!(", {}", h.text));
                selection = page.lines_range(h.line, h.line + 1);
            }
        }
        let feature = feature.and_then(Path::file_name).map(|f| f.to_string_lossy());
        Some(Item {
            node: Node::Contract(path.into()),
            name,
            detail: feature.map_or("Contract".into(), |f| format!("Contract · {f}")),
            path: path.into(),
            range,
            selection,
        })
    }

    /// A file as names give it: from its feature, or else from the project's root.
    fn file_name(&self, path: &Path, feature: Option<&Path>, project: &Path) -> String {
        match feature.and_then(|d| self.ws.feature_at(&d.to_string_lossy())) {
            Some(f) => {
                let feature = self.ws.namespace_for(f).unwrap_or_else(|| f.name.to_string());
                format!("{feature} {}", below(path, &f.dir))
            }
            None => below(path, project),
        }
    }

    /// The contract that has the text on `line` for its own: an entity's text
    /// is the entity's (008:FR-007).
    fn contract_at(&mut self, path: &Path, line: u32) -> Option<&'a Path> {
        let (path, _) = self.ws.contract(path)?;
        (!self.is_entity(path, line)).then_some(path)
    }

    /// The item of the walk that contains the citation at `at`.
    fn holder(&mut self, path: &Path, at: Range) -> Option<Item> {
        match self.contract_at(path, at.start.line) {
            Some(contract) => self.contract(contract),
            None => self.containing(path, at),
        }
    }

    /// What the text at `at` belongs to, by headings even in a contract
    /// (FR-004, FR-005).
    pub(crate) fn containing(&mut self, path: &Path, at: Range) -> Option<Item> {
        let loc = self.ws.loc(path)?;
        let project = loc.root.parent().unwrap_or(&loc.root);
        let page = self.page(path)?;
        let line = at.start.line;
        let whole = page.lines_range(0, page.lines.len() as u32);
        if matches!(loc.role, FileRole::Code(_)) {
            return Some(Item {
                node: Node::Code,
                name: below(path, project),
                detail: "Code".into(),
                path: page.path.to_path_buf(),
                range: whole,
                selection: at,
            });
        }
        if let Some(d) = page.entity_at(line) {
            return self.entity(d);
        }
        let file = self.file_name(path, loc.feature.as_deref(), project);
        let page = self.page(path)?;
        let headings = &page.outline.headings;
        let next = headings.partition_point(|h| h.line <= line);
        let end = headings.get(next).map_or(page.lines.len() as u32, |h| h.line);
        let (name, range, selection) = match next.checked_sub(1).map(|i| &headings[i]) {
            Some(h) => (
                format!("{file}, {}", h.text),
                page.lines_range(h.line, end),
                page.lines_range(h.line, h.line + 1),
            ),
            None => (file, page.lines_range(0, end), at),
        };
        Some(Item {
            node: Node::Section,
            name,
            detail: "Section".into(),
            path: page.path.to_path_buf(),
            range,
            selection,
        })
    }
}

/// The items a walk can start at from `pos` (FR-001, FR-013): one per
/// definition of the entity, the one at the cursor first, the feature that a
/// namespace or the title of a spec names, or the contracts that a path or the
/// title of one does.
pub fn start(ws: &Workspace, path: &Path, pos: Position) -> Vec<Item> {
    let mut items = Items::new(ws);
    let ids = match ws.hit(path, pos) {
        Some(Hit::Ref(r)) => Workspace::symbols(&ws.resolve(path, r), &r.key),
        Some(Hit::Contract(_, found)) => return found.into_iter().filter_map(|c| items.contract(c)).collect(),
        Some(Hit::Namespace(r)) => {
            let (Some(loc), Some((ns, _))) = (ws.loc(path), &r.namespace) else {
                return vec![];
            };
            let named = ws.features_named(&loc.root, ns).into_iter();
            return named.filter_map(|f| items.feature(f)).collect();
        }
        // A definition, or plain text in an entity's.
        _ => match items.defined_at(path, pos.line) {
            Some(Item {
                node: Node::Entity(id), ..
            }) => [id].into(),
            feature => return feature.into_iter().collect(),
        },
    };
    let defs = ids.iter().flat_map(|(f, k)| ws.defs_of(f, k));
    let mut found: Vec<Item> = defs.filter_map(|d| items.entity(d)).collect();
    let here = |i: &Item| i.path == path && i.range.start.line <= pos.line && pos.line <= i.range.end.line;
    found.sort_by_key(|i| (!here(i), i.path.clone(), i.selection.start.line));
    found
}

/// What is defined at `line`, whatever the line cites.
pub fn defined_at(ws: &Workspace, path: &Path, line: u32) -> Option<Item> {
    Items::new(ws).defined_at(path, line)
}

/// Where `node`, an entity or a feature, is defined, by place. A data-model
/// entity often is in two documents.
pub fn definitions(ws: &Workspace, node: &Node) -> Vec<Item> {
    let mut items = Items::new(ws);
    let mut found: Vec<Item> = match node {
        Node::Entity((dir, key)) => {
            let defs = ws.defs_of(dir, key).iter();
            defs.filter_map(|d| items.entity(d)).collect()
        }
        Node::Feature(dir) => {
            let feature = ws.feature_at(&dir.to_string_lossy());
            feature.and_then(|f| items.feature(f)).into_iter().collect()
        }
        Node::Contract(_) | Node::Section | Node::Code => vec![],
    };
    found.sort_by_key(|i| (i.path.clone(), i.selection.start.line));
    found
}

/// The item of the walk that contains the text at `at`.
pub fn holder(ws: &Workspace, path: &Path, at: Range) -> Option<Item> {
    Items::new(ws).holder(path, at)
}

/// What contains the text at `at` as related places give it: a contract's
/// headings are apart there.
pub fn containing(ws: &Workspace, path: &Path, at: Range) -> Option<Item> {
    Items::new(ws).containing(path, at)
}

/// The definition an item stood for when it was sent, wherever an edit has
/// moved it since: of the entity's definitions in `path`, the nearest.
pub fn definition<'a>(ws: &'a Workspace, id: &EntityId, path: &Path, line: u32) -> Option<&'a DefLoc> {
    let defs = ws.defs_of(&id.0, &id.1).iter().filter(|d| d.path == path);
    defs.min_by_key(|d| d.def.range.start.line.abs_diff(line))
}

/// What cites `id`: certain citations before ambiguous ones, then by place.
pub fn citing(ws: &Workspace, id: &EntityId) -> Vec<Step> {
    citing_in(&mut Items::new(ws), id)
}

fn citing_in(items: &mut Items, id: &EntityId) -> Vec<Step> {
    let Some(d) = items.ws.defs_of(&id.0, &id.1).first() else {
        return vec![];
    };
    let Some(loc) = items.ws.loc(&d.path) else {
        return vec![];
    };
    let cited = items.ws.citations(&loc.root, &[id.clone()].into());
    let mut steps = by_item(items, cited.into_iter().map(|c| (c, None)));
    steps.retain(|s| s.item.node != Node::Entity(id.clone()));
    steps
}

/// What names the contract at `path`, in the same order (008:FR-007).
pub fn citing_contract(ws: &Workspace, path: &Path) -> Vec<Step> {
    citing_contract_in(&mut Items::new(ws), path)
}

fn citing_contract_in(items: &mut Items, path: &Path) -> Vec<Step> {
    let cited = items.ws.contract_citations(&BTreeSet::from([path]));
    let mut steps = by_item(items, cited.into_iter().map(|c| (c, None)));
    steps.retain(|s| !matches!(&s.item.node, Node::Contract(p) if p == path));
    steps
}

/// What cites the feature in `dir` from outside it, each item with the
/// entities and contracts it cites, and how many ambiguous citations are left out (FR-013).
pub fn citing_feature(ws: &Workspace, dir: &Path) -> (Vec<Step>, usize) {
    let Some(f) = ws.feature_at(&dir.to_string_lossy()) else {
        return (vec![], 0);
    };
    let (cited, mut left_out) = ws.citations_into(f);
    let named = cited.into_iter().map(|(c, key)| {
        let d = ws.defs_of(&f.dir, key).first();
        (c, d.map(|d| ws.local_id(d)))
    });
    let mut named: Vec<_> = named.collect();
    for (path, _) in ws.contract_files().filter(|(_, c)| c.feature.as_ref() == Some(&f.dir)) {
        for c in ws.contract_citations(&BTreeSet::from([path])) {
            let inside = ws.loc(&c.path).is_some_and(|l| l.feature.as_ref() == Some(&f.dir));
            // An ambiguous path fits a contract of another feature too.
            left_out += usize::from(!inside && c.ambiguous);
            if !inside && !c.ambiguous {
                named.push((c, Some(below(path, &f.dir))));
            }
        }
    }
    (by_item(&mut Items::new(ws), named.into_iter()), left_out)
}

/// One step per item that holds a citation, by place. Each citation can carry
/// the id of what it cites, which then follows the item's name.
fn by_item(items: &mut Items, cited: impl Iterator<Item = (Citation, Option<String>)>) -> Vec<Step> {
    let mut steps: BTreeMap<(PathBuf, u32), Found> = BTreeMap::new();
    for (c, joined) in cited {
        let line = c.range.start.line;
        let line = match items.contract_at(&c.path, line) {
            Some(_) => Some(0),
            None => items.page(&c.path).map(|p| p.item_line(line)),
        };
        let Some(line) = line else { continue };
        // An item can hold many citations; it is described once.
        let found = match steps.entry((c.path.clone(), line)) {
            Entry::Occupied(e) => e.into_mut(),
            Entry::Vacant(e) => match items.holder(&c.path, c.range) {
                Some(item) => e.insert(Found::new(item)),
                None => continue,
            },
        };
        found.add(&c.path, c.range, c.ambiguous, joined);
    }
    finish(steps.into_values(), "→")
}

/// What a citation leads to.
#[derive(Clone, Copy)]
enum Target<'a> {
    Entity(&'a DefLoc),
    Contract(&'a Path),
}

impl<'a> Target<'a> {
    /// Where it is, which is also what tells it from the others.
    fn place(self) -> (&'a Path, Option<Position>) {
        match self {
            Target::Entity(d) => (&d.path, Some(d.def.range.start)),
            Target::Contract(p) => (p, None),
        }
    }

    fn feature(self, ws: &'a Workspace) -> Option<&'a Arc<Path>> {
        match self {
            Target::Entity(d) => Some(&d.feature),
            Target::Contract(p) => ws.contract(p)?.1.feature.as_ref(),
        }
    }

    fn item(self, items: &mut Items<'a>) -> Option<Item> {
        match self {
            Target::Entity(d) => items.entity(d),
            Target::Contract(p) => items.contract(p),
        }
    }
}

/// Every citation in `path` in the order of its text, with what it leads to
/// and whether that is ambiguous.
fn targets<'a>(ws: &'a Workspace, path: &Path) -> Vec<(Range, Vec<Target<'a>>, bool)> {
    let entities = ws.cited_in(path).into_iter();
    let entities = entities.map(|(r, defs, ambiguous)| (r, defs.into_iter().map(Target::Entity).collect(), ambiguous));
    let contracts = ws.contract_paths(path).iter().map(|p| {
        let found = ws.contracts(path, p);
        let ambiguous = found.len() > 1;
        (p.range, found.into_iter().map(Target::Contract).collect(), ambiguous)
    });
    let mut all: Vec<_> = entities.chain(contracts).collect();
    all.sort_by_key(|(r, ..)| (r.start.line, r.start.character));
    all
}

/// What the definition `d` cites in its own text, in the order it does, with
/// certain citations before ambiguous ones. Text that belongs to a definition
/// inside it is that one's.
pub fn cited(ws: &Workspace, d: &DefLoc) -> Vec<Step> {
    cited_by(&mut Items::new(ws), &d.path, Some(d))
}

/// What the contract at `path` cites, in the same order. Text that belongs to
/// an entity it defines is the entity's (008:FR-007).
pub fn cited_by_contract(ws: &Workspace, path: &Path) -> Vec<Step> {
    cited_by(&mut Items::new(ws), path, None)
}

/// What the text of `path` cites that belongs to `d`, or without it to no entity.
fn cited_by(items: &mut Items, path: &Path, d: Option<&DefLoc>) -> Vec<Step> {
    let ws = items.ws;
    let Some(page) = items.page(path) else {
        return vec![];
    };
    let range = d.map(|d| d.def.range);
    let own = |r: &Range| page.entity_at(r.start.line).map(|x| x.def.range) == range;
    let mut cited = targets(ws, path);
    cited.retain(|(r, ..)| own(r));
    let itself = |to: &Target| match (to, d) {
        (Target::Entity(to), Some(d)) => to.feature == d.feature && to.def.key == d.def.key,
        (Target::Contract(to), None) => *to == path,
        _ => false,
    };
    let mut steps: Vec<Found> = Vec::new();
    let mut at: HashMap<(&Path, Option<Position>), usize> = HashMap::new();
    for (range, found, ambiguous) in cited {
        for to in found.into_iter().filter(|to| !itself(to)) {
            let i = match at.entry(to.place()) {
                std::collections::hash_map::Entry::Occupied(e) => *e.get(),
                std::collections::hash_map::Entry::Vacant(e) => {
                    let Some(item) = to.item(items) else { continue };
                    steps.push(Found::new(item));
                    *e.insert(steps.len() - 1)
                }
            };
            steps[i].add(path, range, ambiguous, None);
        }
    }
    finish(steps.into_iter(), "←")
}

/// What the feature in `dir` cites outside itself, each entity or contract with
/// what in the feature cites it, and how many ambiguous citations are left out
/// (FR-013). By place, so that the entities of one feature are together.
pub fn cited_by_feature(ws: &Workspace, dir: &Path) -> (Vec<Step>, usize) {
    let Some(f) = ws.feature_at(&dir.to_string_lossy()) else {
        return (vec![], 0);
    };
    let mut items = Items::new(ws);
    let mut left_out = 0;
    let mut steps: BTreeMap<(&Path, Option<Position>), Found> = BTreeMap::new();
    for path in ws.files_of(f) {
        left_out += ws.shared_namespaces(path);
        let mut cited = targets(ws, path);
        cited.retain(|(_, found, _)| found.iter().all(|to| to.feature(ws) != Some(&f.dir)));
        for (range, found, ambiguous) in cited {
            let holder = items.page(path).and_then(|p| p.entity_at(range.start.line));
            let holder = holder.map_or_else(|| below(path, &f.dir), |d| ws.local_id(d));
            for to in found {
                let found = match steps.entry(to.place()) {
                    Entry::Occupied(e) => e.into_mut(),
                    Entry::Vacant(e) => match to.item(&mut items) {
                        Some(item) => e.insert(Found::new(item)),
                        None => continue,
                    },
                };
                found.add(path, range, ambiguous, Some(holder.clone()));
            }
        }
    }
    (finish(steps.into_values(), "←"), left_out)
}

/// `path` from `dir`, with `/` between its parts. A path elsewhere, as when
/// specs have a repository of their own, starts where the two part.
fn below(path: &Path, dir: &Path) -> String {
    let shared = path.components().zip(dir.components()).take_while(|(a, b)| a == b);
    let parts: Vec<_> = path
        .components()
        .skip(shared.count())
        .map(|c| c.as_os_str().to_string_lossy())
        .collect();
    parts.join("/")
}

/// A step while its citations are gathered.
struct Found {
    step: Step,
    /// What the citations join the item to inside a feature.
    joined: Vec<String>,
}

impl Found {
    fn new(item: Item) -> Self {
        let step = Step {
            item,
            citations: vec![],
            ambiguous: true,
        };
        Found { step, joined: vec![] }
    }

    fn add(&mut self, path: &Path, range: Range, ambiguous: bool, joined: Option<String>) {
        self.step.citations.push((path.to_path_buf(), range));
        self.step.ambiguous &= ambiguous;
        self.joined.extend(joined.filter(|j| !self.joined.contains(j)));
    }
}

/// The steps with their full names, certain ones before ambiguous ones.
fn finish(found: impl Iterator<Item = Found>, arrow: &str) -> Vec<Step> {
    let finish = |Found { mut step, joined }: Found| {
        step.citations
            .sort_by(|(p, a), (q, b)| (p, a.start, a.end).cmp(&(q, b.start, b.end)));
        step.citations.dedup();
        if !joined.is_empty() {
            step.item.name.push_str(&format!(" {arrow} {}", joined.join(", ")));
        }
        if step.ambiguous {
            step.item.name.push_str(" (ambiguous)");
        }
        step
    };
    let mut steps: Vec<Step> = found.map(finish).collect();
    steps.sort_by_key(|s| s.ambiguous);
    steps
}

/// An item of a walk of several steps (data-model.md, Walk).
pub struct Reached {
    /// How many steps from the start, from 1.
    pub step: usize,
    /// What it was reached from; `None` for the start itself.
    pub from: Option<Node>,
    pub found: Step,
}

/// Every item within `steps` steps of `start`, breadth first, each once at
/// its fewest steps (FR-010), and how many ambiguous citations a feature's
/// walk leaves out. With `cites`, what it cites; else what cites it.
///
/// The definitions of one entity are one item here. The start is never an
/// item, and neither is anything inside it when it is a feature.
pub fn walk(ws: &Workspace, start: &Node, cites: bool, steps: usize) -> (Vec<Reached>, usize) {
    let mut items = Items::new(ws);
    let mut out: Vec<Reached> = Vec::new();
    let mut at: HashMap<(PathBuf, String), usize> = HashMap::new();
    let mut left_out = 0;
    let mut from = 0;
    for step in 1..=steps {
        // What the last step reached, which is what this one goes on from.
        let nodes: Vec<Node> = match step {
            1 => vec![start.clone()],
            _ => out[from..].iter().map(|r| r.found.item.node.clone()).collect(),
        };
        from = out.len();
        for node in nodes {
            let next = match &node {
                Node::Entity(id) if cites => {
                    let defs = ws.defs_of(&id.0, &id.1).iter();
                    defs.flat_map(|d| cited_by(&mut items, &d.path, Some(d))).collect()
                }
                Node::Entity(id) => citing_in(&mut items, id),
                Node::Contract(path) if cites => cited_by(&mut items, path, None),
                Node::Contract(path) => citing_contract_in(&mut items, path),
                Node::Feature(dir) => {
                    let (next, left) = match cites {
                        true => cited_by_feature(ws, dir),
                        false => citing_feature(ws, dir),
                    };
                    left_out += left;
                    next
                }
                Node::Section | Node::Code => continue,
            };
            for found in next {
                let inside = match start {
                    Node::Feature(dir) => found.item.path.starts_with(dir),
                    _ => found.item.node == *start,
                };
                if inside {
                    continue;
                }
                let key = match &found.item.node {
                    Node::Entity((dir, key)) => (dir.to_path_buf(), key.display()),
                    _ => (found.item.path.clone(), found.item.range.start.line.to_string()),
                };
                let reached = Reached {
                    step,
                    from: (step > 1).then(|| node.clone()),
                    found,
                };
                match at.get(&key) {
                    None => {
                        at.insert(key, out.len());
                        out.push(reached);
                    }
                    Some(&i) if i >= from => join(&mut out[i], reached),
                    Some(_) => {}
                }
            }
        }
    }
    (out, left_out)
}

/// Adds a second way to an item reached at the same step: another definition
/// of what it was reached from or of the item itself, or a certain citation
/// where the first one was ambiguous.
fn join(old: &mut Reached, new: Reached) {
    if old.found.ambiguous && !new.found.ambiguous {
        *old = new;
    } else if old.from == new.from && old.found.ambiguous == new.found.ambiguous {
        old.found.citations.extend(new.found.citations);
        old.found
            .citations
            .sort_by(|(p, a), (q, b)| (p, a.start, a.end).cmp(&(q, b.start, b.end)));
        old.found.citations.dedup();
    }
}
