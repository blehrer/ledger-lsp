//! The citation walk (spec 005): the items that cite an entity, and the
//! entities an item cites, one step at a time.
//!
//! The citations are the ones find-references gives. This module only says
//! which item each one belongs to, from an outline of the file that is
//! computed for the request and dropped with it (research R3, R4).

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use crate::lsp::{Position, Range};
use crate::syntax::{self, FileRole, Outline};
use crate::text;
use crate::workspace::{DefLoc, EntityId, Hit, Workspace};

/// How much of an entity's text its name holds, in characters.
const NAME_TEXT: usize = 80;

/// What an [`Item`] is (data-model.md, Item).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Node {
    Entity(EntityId),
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
    /// In the file of whichever of the two cites the other; never empty.
    pub citations: Vec<Range>,
    /// Every citation matches more definitions than one.
    pub ambiguous: bool,
}

/// A file as the walk sees it: its real definitions, and its outline.
struct Page<'a> {
    path: &'a Path,
    lines: Vec<&'a str>,
    defs: Vec<&'a DefLoc>,
    outline: Outline,
}

impl<'a> Page<'a> {
    fn new(ws: &'a Workspace, path: &'a Path) -> Option<Self> {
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
    fn item_line(&self, line: u32) -> u32 {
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

    fn extent(&self, d: &DefLoc) -> Range {
        let at = self.defs.iter().position(|x| x.def.range == d.def.range);
        let start = d.def.range.start.line;
        self.lines_range(start, at.map_or(start + 1, |i| self.outline.ends[i]))
    }
}

/// Builds items, reading each file once per request.
struct Items<'a> {
    ws: &'a Workspace,
    pages: HashMap<&'a Path, Page<'a>>,
}

impl<'a> Items<'a> {
    fn new(ws: &'a Workspace) -> Self {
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

    /// The item that contains the citation at `at` (FR-004, FR-005).
    fn containing(&mut self, path: &Path, at: Range) -> Option<Item> {
        let loc = self.ws.loc(path)?;
        let below = |dir: &Path| {
            let rel = path.strip_prefix(dir).unwrap_or(path);
            let parts: Vec<_> = rel.components().map(|c| c.as_os_str().to_string_lossy()).collect();
            parts.join("/")
        };
        let project = loc.root.parent().unwrap_or(&loc.root);
        let page = self.page(path)?;
        let line = at.start.line;
        let whole = page.lines_range(0, page.lines.len() as u32);
        if matches!(loc.role, FileRole::Code(_)) {
            return Some(Item {
                node: Node::Code,
                name: below(project),
                detail: "Code".into(),
                path: page.path.to_path_buf(),
                range: whole,
                selection: at,
            });
        }
        if let Some(d) = page.entity_at(line) {
            return self.entity(d);
        }
        let file = match loc
            .feature
            .as_ref()
            .and_then(|d| self.ws.feature_at(&d.to_string_lossy()))
        {
            Some(f) => {
                let feature = self.ws.namespace_for(f).unwrap_or_else(|| f.name.to_string());
                format!("{feature} {}", below(&f.dir))
            }
            None => below(project),
        };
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

/// The items a walk can start at from `pos` (FR-001): one per definition of
/// the entity, the one at the cursor first.
pub fn start(ws: &Workspace, path: &Path, pos: Position) -> Vec<Item> {
    let mut items = Items::new(ws);
    let ids = match ws.hit(path, pos) {
        Some(Hit::Ref(r)) => Workspace::symbols(&ws.resolve(path, r), &r.key),
        Some(Hit::Namespace(_)) => return vec![],
        // A definition, or plain text in an entity's.
        _ => {
            let entity = items.page(path).and_then(|p| p.entity_at(pos.line));
            let id = entity.map(|d| (d.feature.clone(), d.def.key.clone()));
            id.into_iter().collect()
        }
    };
    let defs = ids.iter().flat_map(|(f, k)| ws.defs_of(f, k));
    let mut found: Vec<Item> = defs.filter_map(|d| items.entity(d)).collect();
    let here = |i: &Item| i.path == path && i.range.start.line <= pos.line && pos.line <= i.range.end.line;
    found.sort_by_key(|i| (!here(i), i.path.clone(), i.selection.start.line));
    found
}

/// The item that contains the text at `at`.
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
    let Some(d) = ws.defs_of(&id.0, &id.1).first() else {
        return vec![];
    };
    let Some(loc) = ws.loc(&d.path) else { return vec![] };
    let mut items = Items::new(ws);
    let mut steps: BTreeMap<(PathBuf, u32), Step> = BTreeMap::new();
    for c in ws.citations(&loc.root, &[id.clone()].into()) {
        let Some(line) = items.page(&c.path).map(|p| p.item_line(c.range.start.line)) else {
            continue;
        };
        // An item can hold many citations; it is described once.
        let step = match steps.entry((c.path.clone(), line)) {
            Entry::Occupied(e) => e.into_mut(),
            Entry::Vacant(e) => match items.containing(&c.path, c.range) {
                Some(item) => e.insert(Step {
                    item,
                    citations: vec![],
                    ambiguous: true,
                }),
                None => continue,
            },
        };
        step.citations.push(c.range);
        step.ambiguous &= c.ambiguous;
    }
    steps.retain(|_, s| s.item.node != Node::Entity(id.clone()));
    let mut steps: Vec<Step> = steps.into_values().collect();
    steps.sort_by_key(|s| s.ambiguous);
    steps.into_iter().map(finish).collect()
}

/// What the definition `d` cites in its own text, in the order it does, with
/// certain citations before ambiguous ones. Text that belongs to a definition inside it is that one's.
pub fn cited(ws: &Workspace, d: &DefLoc) -> Vec<Step> {
    let mut items = Items::new(ws);
    let Some(page) = items.page(&d.path) else {
        return vec![];
    };
    let own = |r: &Range| page.entity_at(r.start.line).is_some_and(|x| x.def.range == d.def.range);
    let mut cited: Vec<_> = ws.cited_in(&d.path).into_iter().filter(|(r, ..)| own(r)).collect();
    cited.sort_by_key(|(r, ..)| (r.start.line, r.start.character));
    let mut steps: Vec<Step> = Vec::new();
    let mut at: HashMap<(&Path, Position), usize> = HashMap::new();
    for (range, defs, ambiguous) in cited {
        for to in defs {
            if to.feature == d.feature && to.def.key == d.def.key {
                continue;
            }
            let key = (to.path.as_path(), to.def.range.start);
            if let Some(&i) = at.get(&key) {
                steps[i].citations.push(range);
                steps[i].ambiguous &= ambiguous;
            } else if let Some(item) = items.entity(to) {
                at.insert(key, steps.len());
                steps.push(Step {
                    item,
                    citations: vec![range],
                    ambiguous,
                });
            }
        }
    }
    steps.sort_by_key(|s| s.ambiguous);
    steps.into_iter().map(finish).collect()
}

fn finish(mut s: Step) -> Step {
    s.citations.sort_by_key(|r| (r.start.line, r.start.character));
    s.citations.dedup();
    if s.ambiguous {
        s.item.name.push_str(" (ambiguous)");
    }
    s
}
