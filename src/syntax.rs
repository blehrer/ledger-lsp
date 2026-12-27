//! Parser for the island grammars in `specs/001-ledger-lsp/contracts/grammar`.
//!
//! Each `// grammar: <rule>` marker names the production the code next to it
//! implements. The `grammar_rules` test keeps markers and productions in step.

use std::collections::HashSet;
use std::sync::LazyLock;

use crate::lsp::Range;
use regex::Regex;

use crate::code::Language;
use crate::text;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    Fr,
    Nfr,
    Sc,
    Story,
    Task,
    Check,
    Entity,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Kind::Fr => "Functional requirement",
            Kind::Nfr => "Non-functional requirement",
            Kind::Sc => "Success criterion",
            Kind::Story => "User story",
            Kind::Task => "Task",
            Kind::Check => "Checklist item",
            Kind::Entity => "Entity",
        }
    }
}

/// An entity's identity inside a feature. Ids compare by value, so `FR-1`
/// and `FR-001` share a key.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Key {
    pub kind: Kind,
    pub name: Box<str>,
}

impl Key {
    pub fn new(kind: Kind, name: impl Into<Box<str>>) -> Self {
        Key {
            kind,
            name: name.into(),
        }
    }

    /// The order of ids of one kind: a story's `P`, the numbers, the suffix.
    /// `None` for an entity name.
    fn order(&self) -> Option<(bool, Vec<u64>, &str)> {
        if self.kind == Kind::Entity {
            return None;
        }
        let digits = self.name.strip_prefix('P');
        let id = digits.unwrap_or(&self.name);
        let end = id.find(|c: char| c != '.' && !c.is_ascii_digit()).unwrap_or(id.len());
        let numbers = id[..end].split('.').map(str::parse).collect::<Result<_, _>>().ok()?;
        Some((digits.is_some(), numbers, &id[end..]))
    }

    /// Canonical spelling, as SpecKit templates write it.
    pub fn display(&self) -> String {
        let n = &self.name;
        let padded = |w: usize| {
            let end = n.find(|c: char| !c.is_ascii_digit()).unwrap_or(n.len());
            format!("{:0>w$}{}", &n[..end], &n[end..])
        };
        match self.kind {
            Kind::Fr => format!("FR-{}", padded(3)),
            Kind::Nfr => format!("NFR-{}", padded(3)),
            Kind::Sc => format!("SC-{}", padded(3)),
            Kind::Task => format!("T{}", padded(3)),
            Kind::Check => format!("CHK{}", padded(3)),
            Kind::Story => format!("US{n}"),
            Kind::Entity => n.to_string(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Def {
    pub key: Key,
    pub range: Range,
    /// The defining line's text after the id.
    pub text: Box<str>,
    /// A data-model heading that counts only if spec.md lists the name.
    pub tentative: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Plain,
    /// A task's story marker: the story is the task's parent.
    Parent,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ref {
    pub key: Key,
    pub namespace: Option<(Box<str>, Range)>,
    pub range: Range,
    pub role: Role,
}

/// Two ids written as a range, such as `SC-001 to SC-005`. The ids between
/// them are cited too; the ends are [`Ref`]s of their own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Span {
    pub from: Key,
    pub to: Key,
    pub namespace: Option<(Box<str>, Range)>,
    /// From the start of the first id to the end of the second.
    pub range: Range,
}

impl Span {
    /// Whether `key` lies between the two ends.
    pub fn covers(&self, key: &Key) -> bool {
        key.kind == self.from.kind
            && matches!(
                (self.from.order(), key.order(), self.to.order()),
                (Some(from), Some(key), Some(to)) if from.0 == key.0 && key.0 == to.0 && from < key && key < to
            )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileRole {
    Spec,
    Tasks,
    Checklist,
    DataModel,
    Other,
    /// Not Markdown: cites entities in comments and strings, defines none.
    Code(Language),
}

/// A path that may name a contract (spec 008). Whether it does depends on
/// the files there are, so [`crate::workspace::Workspace::contracts`] says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContractPath {
    /// The path as written, without a section or closing full stops.
    pub path: Box<str>,
    /// The path, or the whole link.
    pub range: Range,
    pub place: Place,
}

/// Where a contract path is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Text,
    Link,
    Comment,
    String,
}

#[derive(Debug, Default)]
pub struct Parsed {
    pub defs: Vec<Def>,
    pub refs: Vec<Ref>,
    pub spans: Vec<Span>,
    pub paths: Vec<ContractPath>,
    pub title: Option<Box<str>>,
    /// Lines inside mermaid fences, as half-open `(start, end)` line spans.
    pub skipped: Vec<(u32, u32)>,
}

impl Parsed {
    pub fn is_skipped(&self, line: u32) -> bool {
        self.skipped.iter().any(|&(s, e)| s <= line && line < e)
    }
}

// grammar: reference
// grammar: qualified-ref
// grammar: local-ref
// grammar: namespace
// grammar: feature-number
// grammar: slug-part
// grammar: entity-id
// grammar: requirement-id
// grammar: criterion-id
// grammar: story-id
// grammar: task-id
// grammar: check-id
// grammar: story-phrase
// grammar: story-tag
// grammar: number
// grammar: suffix
// grammar: digit
// grammar: entity-name
static REF: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"\b(?:(?P<ns>[0-9]{3,}(?:-[a-z0-9]+)*):)?",
        r"(?:(?P<req>N?FR|SC)-(?P<reqn>[0-9]+(?:\.[0-9]+)*[a-z]?)",
        r"|US-?(?P<us>P?[0-9]{1,3}[A-Za-z]?)",
        r"|User Story[ \t]+(?P<phrase>P?[0-9]{1,3}[A-Za-z]?)",
        r"|T(?P<task>[0-9]{3,}[a-z]?)",
        r"|CHK(?P<chk>[0-9]{3,})",
        r"|(?P<ent>[A-Z][A-Za-z0-9_]*))\b",
    ))
    .unwrap()
});

// grammar: fence
// grammar: fence-open
// grammar: fence-marker
// grammar: backtick-marker
// grammar: tilde-marker
// grammar: info-string
// grammar: indent
static FENCE_OPEN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^ {0,3}(`{3,}|~{3,})[ \t]*([^ \t`]*)").unwrap());

// grammar: heading
// grammar: heading-marker
// grammar: heading-text
static HEADING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^ {0,3}(#{1,6})[ \t]+(.*?)[ \t#]*$").unwrap());

// grammar: list-item
// grammar: bullet
// grammar: checkbox
// grammar: list-text
// grammar: bold-open
// grammar: bold-close
static ITEM_ID: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"^(?:[ \t]*(?:[-*+]|[0-9]+\.)[ \t]+(?P<box>\[[^\]]\][ \t]+)?(?:\*\*)?",
        r"| {0,3}#{2,6}[ \t]+(?:\*\*)?",
        r"|[ \t]*\*\*)",
        r"(?P<id>(?:N?FR|SC)-[0-9]+(?:\.[0-9]+)*[a-z]?|T[0-9]{3,}[a-z]?|CHK[0-9]{3,})\b(?:\*\*)?[ \t]*:?[ \t]*",
    ))
    .unwrap()
});

// grammar: entity-item
// grammar: entity-label
static ENTITY_ITEM: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[ \t]*(?:[-*+]|[0-9]+\.)[ \t]+\*\*(?P<label>[^*\n]+?)\*\*[ \t]*:?[ \t]*").unwrap());

// grammar: task-marker
// grammar: parallel-marker
// grammar: story-marker
static TASK_MARKER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[ \t]+\[(?:P[0-9]*|US-?P?[0-9]+[A-Za-z]?)\]").unwrap());

// grammar: entity-heading
// grammar: ordinal
// grammar: entity-prefix
// grammar: entity-title
static DM_HEADING: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:[0-9]+\.[ \t]+)?(?P<prefix>Entity:[ \t]*)?(?P<tick>`)?(?P<name>[^`]+?)`?$").unwrap()
});

// grammar: range-ref
// grammar: range-separator
// grammar: markup
static RANGE_SEPARATOR: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[`*]*(?:[ \t]*(?:-|–|…|\.\.\.?)[ \t]*|[ \t]+(?:to|through)[ \t]+)[`*]*$").unwrap());

// grammar: contract-ref
// grammar: contract-path
// grammar: path-part
static CONTRACT_PATH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\w.@~+/-]*contracts/[\w.@~+/-]+").unwrap());

// grammar: contract-link
// grammar: link-target
// grammar: link-section
// grammar: link-title
static LINK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"\[[^\]\n]*\]\([ \t]*",
        r"(?:<(?P<angled>[^>#\n]+)(?:#[^>\n]*)?>|(?P<bare>[^)\s#<]+)(?:#[^)\s]*)?)",
        r"(?:[ \t]+[^)\n]*)?\)",
    ))
    .unwrap()
});

/// Strips leading zeros from the digit run of an id, keeping a suffix.
fn normalize_number(s: &str) -> String {
    let (prefix, rest) = match s.strip_prefix('P') {
        Some(r) => ("P", r),
        None => ("", s),
    };
    let digits_end = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
    let digits = rest[..digits_end].trim_start_matches('0');
    let digits = if digits.is_empty() { "0" } else { digits };
    format!("{prefix}{digits}{}", &rest[digits_end..])
}

fn key_of(caps: &regex::Captures) -> Option<Key> {
    let k = if let Some(req) = caps.name("req") {
        let kind = match req.as_str() {
            "FR" => Kind::Fr,
            "NFR" => Kind::Nfr,
            _ => Kind::Sc,
        };
        Key::new(kind, normalize_number(&caps["reqn"]))
    } else if let Some(m) = caps.name("us").or(caps.name("phrase")) {
        Key::new(Kind::Story, normalize_number(&m.as_str().to_ascii_uppercase()))
    } else if let Some(m) = caps.name("task") {
        Key::new(Kind::Task, normalize_number(m.as_str()))
    } else if let Some(m) = caps.name("chk") {
        Key::new(Kind::Check, normalize_number(m.as_str()))
    } else {
        // A bare capitalized word is an entity reference only when qualified.
        caps.name("ns")?;
        Key::new(Kind::Entity, &caps["ent"])
    };
    Some(k)
}

/// The key a definition id like `FR-001` or `T012` stands for.
pub fn key_of_id(id: &str) -> Option<Key> {
    let caps = REF.captures(id)?;
    (caps.get(0)?.as_str() == id).then(|| key_of(&caps)).flatten()
}

pub fn file_role(file_name: &str) -> FileRole {
    match file_name {
        _ if file_name == "spec.md" || file_name.ends_with(".spec.md") => FileRole::Spec,
        "tasks.md" => FileRole::Tasks,
        "data-model.md" => FileRole::DataModel,
        _ => FileRole::Other,
    }
}

/// A single PascalCase identifier with two or more capitals and a lower-case letter.
fn is_pascal_name(s: &str) -> bool {
    let mut chars = s.chars();
    chars.next().is_some_and(|c| c.is_ascii_uppercase())
        && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        && s.chars().filter(char::is_ascii_uppercase).count() >= 2
        && s.chars().any(|c| c.is_ascii_lowercase())
}

fn is_entity_name(s: &str) -> bool {
    s.chars().next().is_some_and(|c| c.is_ascii_uppercase()) && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Whether `rest`, a heading's text after an id like `US1`, makes the heading
/// the story's own, as in `US1 (P1) - Browse albums`. `US1 Validation`,
/// `US-021-001: Browse` and `US1-US3: Shared` are headings about something else.
fn is_story_title(rest: &str) -> bool {
    // grammar: story-note
    let rest = rest.trim_start();
    let rest = match rest.strip_prefix('(').and_then(|r| r.split_once(')')) {
        Some((_, after)) => after.trim_start(),
        None => rest,
    };
    let Some(title) = rest.strip_prefix(['-', '–', '—', ':']) else {
        return rest.is_empty();
    };
    let glued_number = rest.starts_with('-') && title.starts_with(|c: char| c.is_ascii_digit());
    let title = title.trim_start();
    !glued_number
        && REF
            .captures(title)
            .is_none_or(|c| c.get(0).unwrap().start() > 0 || c.name("us").is_none())
}

struct Fence {
    ch: u8,
    len: usize,
    mermaid: bool,
    start: u32,
}

impl Fence {
    /// The fence that `line` opens, if it opens one.
    fn open(line: &str, no: u32) -> Option<Fence> {
        // grammar: backtick-info
        let c = FENCE_OPEN
            .captures(line)
            .filter(|c| !(c[1].starts_with('`') && line[c.get(1).unwrap().end()..].contains('`')))?;
        let marker = &c[1];
        Some(Fence {
            ch: marker.as_bytes()[0],
            len: marker.len(),
            mermaid: c[2].eq_ignore_ascii_case("mermaid"),
            start: no,
        })
    }

    fn is_closed_by(&self, line: &str) -> bool {
        // grammar: fence-close
        let t = line.trim_start_matches(' ');
        let indent = line.len() - t.len();
        let run = t.bytes().take_while(|&b| b == self.ch).count();
        indent <= 3 && run >= self.len && t[run..].trim().is_empty()
    }
}

/// The tasks that have an item with a checkbox. Another line that starts with
/// the id of one, such as `- T004, T005 can run in parallel`, only cites it.
fn checkbox_tasks(text: &str) -> HashSet<Key> {
    // grammar: task-mention
    let mut found = HashSet::new();
    let mut fence: Option<Fence> = None;
    for (no, line) in (0u32..).zip(text::lines(text)) {
        if let Some(f) = &fence {
            if f.is_closed_by(line) {
                fence = None;
            }
        } else if let Some(f) = Fence::open(line, no) {
            fence = Some(f);
        } else if let Some(c) = ITEM_ID.captures(line)
            && c.name("box").is_some()
        {
            found.extend(key_of_id(&c["id"]));
        }
    }
    found
}

// grammar: document
// grammar: line
// grammar: other-line
// grammar: eol
// grammar: ws
// grammar: spec-document
// grammar: tasks-document
// grammar: checklist-document
// grammar: data-model-document
// grammar: definition-text
pub fn parse(text: &str, role: FileRole) -> Parsed {
    let mut out = Parsed::default();
    let checked = match role {
        FileRole::Tasks => checkbox_tasks(text),
        _ => HashSet::new(),
    };
    let mut fence: Option<Fence> = None;
    // Level of the open "Key Entities" heading, if any.
    let mut entities_level: Option<usize> = None;

    for (no, line) in text::lines(text).enumerate() {
        let no = no as u32;

        if let Some(f) = &fence {
            // grammar: fence-body
            if f.is_closed_by(line) {
                if f.mermaid {
                    out.skipped.push((f.start, no));
                }
                fence = None;
            } else if !f.mermaid {
                scan_refs(&mut out, no, line, line, &[]);
            }
            continue;
        }

        if let Some(f) = Fence::open(line, no) {
            fence = Some(f);
            continue;
        }

        let mut taken: Vec<(usize, usize)> = Vec::new();
        let mut parents: Vec<(usize, usize)> = Vec::new();

        if let Some(h) = HEADING.captures(line) {
            let level = h[1].len();
            let body = h.get(2).unwrap();
            if entities_level.is_some_and(|l| level <= l) {
                entities_level = None;
            }
            match role {
                FileRole::Spec => {
                    // grammar: title-line
                    // grammar: feature-name
                    if level == 1
                        && let Some(name) = body.as_str().strip_prefix("Feature Specification:")
                    {
                        out.title.get_or_insert_with(|| name.trim().into());
                    }
                    // grammar: entities-section
                    // grammar: entities-heading
                    if body.as_str().starts_with("Key Entities") {
                        entities_level = Some(level);
                    }
                    // grammar: story-heading
                    // grammar: story-title
                    if (2..=4).contains(&level)
                        && let Some(c) = REF.captures(body.as_str())
                        && let whole = c.get(0).unwrap()
                        && whole.start() == 0
                        && c.name("ns").is_none()
                        && let Some(tag) = c
                            .name("phrase")
                            .or(c.name("us").filter(|_| is_story_title(&body.as_str()[whole.end()..])))
                    {
                        let (s, e) = (body.start(), body.start() + whole.end());
                        let title = body.as_str()[whole.end()..]
                            .trim_start()
                            .trim_start_matches(['-', '–', '—', ':'])
                            .trim();
                        out.defs.push(Def {
                            key: Key::new(Kind::Story, normalize_number(&tag.as_str().to_ascii_uppercase())),
                            range: text::range(no, line, s, e),
                            text: title.into(),
                            tentative: false,
                        });
                        taken.push((s, e));
                    }
                }
                FileRole::DataModel if (2..=4).contains(&level) => {
                    if let Some(c) = DM_HEADING.captures(body.as_str()) {
                        let name = c.name("name").unwrap();
                        let explicit = c.name("prefix").is_some() || c.name("tick").is_some();
                        let n = name.as_str().trim();
                        let ok_explicit = explicit && (is_entity_name(n) || c.name("prefix").is_some());
                        // grammar: pascal-name
                        // grammar: known-entity
                        let tentative = !ok_explicit && !is_pascal_name(n);
                        if !n.is_empty() {
                            let s = body.start() + name.start();
                            out.defs.push(Def {
                                key: Key::new(Kind::Entity, n),
                                range: text::range(no, line, s, s + n.len()),
                                text: "".into(),
                                tentative,
                            });
                        }
                    }
                }
                _ => {}
            }
        }
        let is_heading = HEADING.is_match(line);
        {
            // grammar: requirement-item
            // grammar: criterion-item
            // grammar: task-item
            // grammar: check-item
            // grammar: id-lead
            if taken.is_empty()
                && let Some(c) = ITEM_ID.captures(line)
            {
                let id = c.name("id").unwrap();
                let key = key_of_id(id.as_str());
                let wanted = match (&key, role) {
                    (Some(k), FileRole::Spec) => matches!(k.kind, Kind::Fr | Kind::Nfr | Kind::Sc),
                    (Some(k), FileRole::Tasks) => {
                        k.kind == Kind::Task && (c.name("box").is_some() || !checked.contains(k))
                    }
                    (Some(k), FileRole::Checklist) => k.kind == Kind::Check,
                    _ => false,
                };
                if wanted {
                    let mut rest = c.get(0).unwrap().end();
                    if role == FileRole::Tasks {
                        // Markers follow the id: "T012 [P] [US1] ...".
                        rest = id.end() + line[id.end()..].find(|c| c != '*').unwrap_or(0);
                        while let Some(m) = TASK_MARKER.find(&line[rest..]) {
                            parents.push((rest, rest + m.end()));
                            rest += m.end();
                        }
                    }
                    out.defs.push(Def {
                        key: key.unwrap(),
                        range: text::range(no, line, id.start(), id.end()),
                        text: line[rest..].trim().trim_end_matches(['*', '#', ' ']).into(),
                        tentative: false,
                    });
                    taken.push((id.start(), id.end()));
                }
            } else if !is_heading
                && entities_level.is_some()
                && let Some(c) = ENTITY_ITEM.captures(line)
            {
                let label = c.name("label").unwrap();
                let name = label.as_str().trim().trim_end_matches(':').trim_matches('`').trim();
                if !name.is_empty() {
                    let s = label.start() + label.as_str().find(name).unwrap_or(0);
                    out.defs.push(Def {
                        key: Key::new(Kind::Entity, name),
                        range: text::range(no, line, s, s + name.len()),
                        text: line[c.get(0).unwrap().end()..].trim().into(),
                        tentative: false,
                    });
                }
            }
        }

        scan_refs(&mut out, no, line, line, &taken);
        if !parents.is_empty() {
            for r in out.refs.iter_mut().rev().take_while(|r| r.range.start.line == no) {
                let start = text::byte_of_col(line, r.range.start.character);
                if r.key.kind == Kind::Story && parents.iter().any(|&(s, e)| s <= start && start < e) {
                    r.role = Role::Parent;
                }
            }
        }
    }
    if let Some(f) = fence.filter(|f| f.mermaid) {
        // An unclosed mermaid fence runs to the end of the document.
        out.skipped.push((f.start, u32::MAX));
    }
    out
}

/// A heading outside every fenced block.
pub struct Heading {
    pub line: u32,
    pub level: usize,
    pub text: Box<str>,
}

/// What a Markdown document is divided into: its headings, and how far the
/// text of each definition reaches (spec 005, research R3).
#[derive(Default)]
pub struct Outline {
    pub headings: Vec<Heading>,
    /// For each definition line, in the order given, the line after its text.
    pub ends: Vec<u32>,
}

/// The outline of `text`, whose definitions start on the lines `defs`, in order.
pub fn outline(text: &str, defs: &[u32]) -> Outline {
    static BULLET: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[ \t]*(?:[-*+]|[0-9]+\.)[ \t]").unwrap());
    let lines: Vec<&str> = text::lines(text).collect();
    let mut headings = Vec::new();
    let mut fence: Option<Fence> = None;
    for (no, line) in (0u32..).zip(&lines) {
        // Most lines are neither, and the expressions are slower to say so.
        if !line.trim_start_matches(' ').starts_with(['#', '`', '~']) {
            continue;
        }
        if let Some(f) = &fence {
            if f.is_closed_by(line) {
                fence = None;
            }
        } else if let Some(f) = Fence::open(line, no) {
            fence = Some(f);
        } else if let Some(h) = HEADING.captures(line) {
            headings.push(Heading {
                line: no,
                level: h[1].len(),
                text: h[2].into(),
            });
        }
    }
    let indent = |line: &str| -> usize {
        let blank = line.chars().take_while(|c| matches!(c, ' ' | '\t'));
        blank.map(|c| if c == '\t' { 4 } else { 1 }).sum()
    };
    let is_def = |no: u32| defs.binary_search(&no).is_ok();
    let end_of = |start: u32| -> u32 {
        // The first heading from here on; the definition's own, or the next.
        let at = headings.partition_point(|h| h.line < start);
        let own = headings.get(at).filter(|h| h.line == start);
        if let Some(own) = own {
            let next = headings[at + 1..].iter().find(|h| h.level <= own.level);
            return next.map_or(lines.len() as u32, |h| h.line);
        }
        let limit = headings.get(at).map_or(lines.len() as u32, |h| h.line);
        let first = lines[start as usize];
        let (base, in_list) = (indent(first), BULLET.is_match(first));
        let (mut end, mut after_blank) = (start + 1, false);
        for no in start + 1..limit {
            let line = lines[no as usize];
            if line.trim().is_empty() {
                if !in_list {
                    break;
                }
                after_blank = true;
                continue;
            }
            let ends = match in_list {
                true => indent(line) <= base && (after_blank || BULLET.is_match(line) || is_def(no)),
                false => BULLET.is_match(line) || is_def(no),
            };
            if ends {
                break;
            }
            after_blank = false;
            end = no + 1;
        }
        end
    };
    let ends = defs.iter().map(|&d| end_of(d)).collect();
    Outline { headings, ends }
}

/// The references in a code file: `masked` is `text` with everything outside
/// its comments and strings blanked ([`crate::code::mask`]). A code file
/// defines nothing (spec 003, FR-009).
pub fn parse_code(masked: &str, text: &str) -> Parsed {
    let mut out = Parsed::default();
    for (no, (line, original)) in text::lines(masked).zip(text::lines(text)).enumerate() {
        scan_refs(&mut out, no as u32, line, original, &[]);
    }
    out
}

/// The contract paths in a Markdown document. `parsed` is what [`parse`] made
/// of it, and `in_contracts` whether it lies in a contracts folder itself:
/// only there can a link reach a contract without naming the folder.
pub fn contract_paths(text: &str, parsed: &Parsed, in_contracts: bool) -> Vec<ContractPath> {
    let mut out = Vec::new();
    if !in_contracts && !text.contains("contracts/") {
        return out;
    }
    for (no, line) in (0u32..).zip(text::lines(text)) {
        let candidate = line.contains("contracts/") || in_contracts && line.contains("](");
        if !candidate || parsed.is_skipped(no) {
            continue;
        }
        let mut links: Vec<std::ops::Range<usize>> = Vec::new();
        for c in LINK.captures_iter(line) {
            let target = c.name("angled").or(c.name("bare")).unwrap().as_str();
            let path = percent_decoded(target);
            let web = path.contains("://");
            if !web && !in_contracts && !names_contracts(&path) {
                continue;
            }
            let whole = c.get(0).unwrap().range();
            if !web {
                out.push(ContractPath {
                    path: path.into(),
                    range: text::range(no, line, whole.start, whole.end),
                    place: Place::Link,
                });
            }
            links.push(whole);
        }
        for (at, path) in paths_in(line) {
            if !links.iter().any(|l| l.contains(&at.start)) {
                out.push(ContractPath {
                    path: path.into(),
                    range: text::range(no, line, at.start, at.end),
                    place: Place::Text,
                });
            }
        }
    }
    out
}

/// The contract paths in a code file: `masked` holds only its comments and
/// strings, with the byte offsets of `text`.
pub fn contract_paths_in_code(masked: &crate::code::Masked, text: &str) -> Vec<ContractPath> {
    let mut out = Vec::new();
    if !masked.text.contains("contracts/") {
        return out;
    }
    let mut start = 0;
    for (no, line) in (0u32..).zip(masked.text.split('\n')) {
        for (at, path) in paths_in(line) {
            // A comment's own `//` may touch the path.
            let path = if path.starts_with("//") {
                path.trim_start_matches('/')
            } else {
                path
            };
            if path.starts_with('/') || !names_contracts(path) {
                continue;
            }
            let from = at.end - path.len();
            let string = masked.strings.partition_point(|s| s.end <= start + from);
            let in_string = masked.strings.get(string).is_some_and(|s| s.start <= start + from);
            out.push(ContractPath {
                path: path.into(),
                range: text::range(no, &text[start..start + line.len()], from, at.end),
                place: if in_string { Place::String } else { Place::Comment },
            });
        }
        start += line.len() + 1;
    }
    out
}

/// The runs in `line` that are paths through a `contracts/` folder, and where.
fn paths_in(line: &str) -> impl Iterator<Item = (std::ops::Range<usize>, &str)> {
    // grammar: path-context
    let found = line.contains("contracts/").then(|| CONTRACT_PATH.find_iter(line));
    found.into_iter().flatten().filter_map(|m| {
        let path = m.as_str().trim_end_matches('.');
        let before = line[..m.start()].chars().next_back();
        let part_of_more = match before {
            // `https://host/contracts/x`
            Some(':') => path.starts_with("//"),
            // `**/contracts/x` is a pattern, `**contracts/x**` is bold.
            Some('*') => path.starts_with('/'),
            _ => false,
        };
        (!part_of_more && names_contracts(path)).then(|| (m.start()..m.start() + path.len(), path))
    })
}

/// Whether `path` leads through a folder named `contracts` to something in it.
fn names_contracts(path: &str) -> bool {
    let mut parts = path.split('/');
    parts.any(|p| p == "contracts") && !path.ends_with('/') && parts.next().is_some()
}

/// `target` with its `%20`s read, as a Markdown link writes a space.
fn percent_decoded(target: &str) -> String {
    let mut bytes = Vec::with_capacity(target.len());
    let mut rest = target.as_bytes();
    while let [first, tail @ ..] = rest {
        let code = tail.get(..2).filter(|_| *first == b'%');
        let code = code.and_then(|hex| u8::from_str_radix(std::str::from_utf8(hex).ok()?, 16).ok());
        bytes.push(code.unwrap_or(*first));
        rest = if code.is_some() { &tail[2..] } else { tail };
    }
    String::from_utf8(bytes).unwrap_or_else(|_| target.into())
}

/// Whether `text` holds a reference to one of `keys`, or a range over one,
/// anywhere: also in code outside comments and strings, so it can say yes
/// too often.
pub fn may_cite(text: &str, keys: &HashSet<Key>) -> bool {
    let found = parse_code(text, text);
    let spans = |s: &Span| keys.iter().any(|k| s.covers(k));
    found.refs.iter().any(|r| keys.contains(&r.key)) || found.spans.iter().any(spans)
}

/// Finds the references in `line`. `original` is the same line before any
/// masking, with the same byte offsets; positions count its characters.
fn scan_refs(out: &mut Parsed, no: u32, line: &str, original: &str, taken: &[(usize, usize)]) {
    if !line.bytes().any(|b| b.is_ascii_uppercase()) {
        return;
    }
    // The last id on the line, and where it is: a range may start there.
    let mut last: Option<(Key, Option<&str>, std::ops::Range<usize>)> = None;
    for c in REF.captures_iter(line) {
        let whole = c.get(0).unwrap();
        let Some(key) = key_of(&c) else { continue };

        // grammar: id-context
        // `US-021-001` is one larger id, not US21 followed by text.
        if line.as_bytes()[whole.end()..].starts_with(b"-")
            && line[whole.end() + 1..].starts_with(|c: char| c.is_ascii_digit())
        {
            continue;
        }
        // grammar: ns-context
        // `cdm:position:22214:IBM` and `host:8080:T001` are keys, not namespaces.
        if c.name("ns").is_some()
            && whole.start() > 0
            && matches!(line.as_bytes()[whole.start() - 1], b':' | b'/' | b'.' | b'#' | b'-')
        {
            continue;
        }
        let ns = c
            .name("ns")
            .map(|n| (n.as_str(), text::range(no, original, n.start(), n.end())));
        if let Some((from, from_ns, at)) = last.replace((key.clone(), ns.map(|n| n.0), whole.range()))
            && from.kind == key.kind
            && from_ns == ns.map(|n| n.0)
            && from.order() < key.order()
            && RANGE_SEPARATOR.is_match(&line[at.end..whole.start()])
        {
            out.spans.push(Span {
                from,
                to: key.clone(),
                namespace: ns.map(|(n, r)| (n.into(), r)),
                range: text::range(no, original, at.start, whole.end()),
            });
        }
        // A qualified reference starts with its namespace, which no definition covers.
        if taken.iter().any(|&(s, e)| s <= whole.start() && whole.start() < e) {
            continue;
        }
        out.refs.push(Ref {
            key,
            namespace: ns.map(|(n, r)| (n.into(), r)),
            range: text::range(no, original, whole.start(), whole.end()),
            role: Role::Plain,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(p: &Parsed) -> Vec<String> {
        p.defs.iter().map(|d| d.key.display()).collect()
    }

    #[test]
    fn spec_defines_requirements_stories_and_entities() {
        let src = "# Feature Specification: Photo Albums\n\
### User Story 1 - Browse albums (Priority: P1)\n\
- **FR-001**: System MUST show albums, see SC-001\n\
- **SC-001**: Fast\n\
### Key Entities\n\
- **Album**: a set of photos\n\
- **Storage Box**: shelf\n\
## Success Criteria\n\
- **Bold**: not an entity\n";
        let p = parse(src, FileRole::Spec);
        assert_eq!(p.title.as_deref(), Some("Photo Albums"));
        assert_eq!(keys(&p), ["US1", "FR-001", "SC-001", "Album", "Storage Box"]);
        assert_eq!(&*p.defs[0].text, "Browse albums (Priority: P1)");
        // SC-001 is cited on the FR-001 line.
        assert_eq!(p.refs.len(), 1);
        assert_eq!(p.refs[0].key, Key::new(Kind::Sc, "1"));
    }

    #[test]
    fn story_id_headings_define_stories() {
        // speckit-companion 407, openelis 788 and OGC-62.
        let src = "### US1 (P1) — Completion writes back\n\
### US2 - Insert a phrase (Priority: P1)\n\
#### US-021A: View tests\n\
### US4\n";
        let p = parse(src, FileRole::Spec);
        let got: Vec<_> = p.defs.iter().map(|d| (d.key.display(), &*d.text)).collect();
        assert_eq!(
            got,
            [
                ("US1".into(), "(P1) — Completion writes back"),
                ("US2".into(), "Insert a phrase (Priority: P1)"),
                ("US21A".into(), "View tests"),
                ("US4".into(), "")
            ]
        );
        assert!(p.refs.is_empty());
        assert_eq!(
            (p.defs[2].range.start.character, p.defs[2].range.end.character),
            (5, 12)
        );
    }

    #[test]
    fn headings_that_only_mention_a_story_define_nothing() {
        let src = "### US1 Validation\n### US-021-001: Larger id\n### US1-US3: Shared\n### US1 – US3\n\
### About US1: notes\n### 001:US1 - Elsewhere\n# US1: Title level\n";
        assert!(keys(&parse(src, FileRole::Spec)).is_empty());
        // Only spec.md defines stories.
        assert!(keys(&parse("### US1: Quickstart\n", FileRole::Other)).is_empty());
    }

    #[test]
    fn task_story_markers_are_parent_refs() {
        let p = parse(
            "- [ ] T012 [P] [US1] Create model for FR-001 and US2\n- [x] **T013** [US-2] Done\n",
            FileRole::Tasks,
        );
        assert_eq!(keys(&p), ["T012", "T013"]);
        let roles: Vec<_> = p.refs.iter().map(|r| (r.key.display(), r.role)).collect();
        assert_eq!(
            roles,
            [
                ("US1".into(), Role::Parent),
                ("FR-001".into(), Role::Plain),
                ("US2".into(), Role::Plain),
                ("US2".into(), Role::Parent)
            ]
        );
        assert_eq!(&*p.defs[0].text, "Create model for FR-001 and US2");
    }

    #[test]
    fn a_line_about_a_checkbox_task_does_not_define_it() {
        let text = "- [ ] T001 One\n- [x] **T002** Two\n\n- T001, T002 can run in parallel\n**T001-T003** are first\n\
                    - T003 No checkbox anywhere\n```\n- [ ] T004 In a fence\n```\n- T004 Four\n";
        let p = parse(text, FileRole::Tasks);
        let defs: Vec<_> = p.defs.iter().map(|d| (d.key.display(), d.range.start.line)).collect();
        let want = [("T001", 0), ("T002", 1), ("T003", 5), ("T004", 9)];
        assert_eq!(defs, want.map(|(k, l)| (k.to_string(), l)));
        let refs: Vec<_> = p.refs.iter().map(|r| (r.key.display(), r.range.start.line)).collect();
        let want = [("T001", 3), ("T002", 3), ("T001", 4), ("T003", 4), ("T004", 7)];
        assert_eq!(refs, want.map(|(k, l)| (k.to_string(), l)));
        assert_eq!(p.spans.len(), 1, "T001-T003 covers T002");
    }

    #[test]
    fn ranges_cover_the_ids_between_their_ends() {
        let spans = |line: &str| parse(line, FileRole::Other).spans;
        for line in [
            "SC-001 to SC-005",
            "SC-001 through SC-005",
            "SC-001-SC-005",
            "SC-001–SC-005",
            "SC-001 – SC-005",
            "SC-001..SC-005",
            "SC-001...SC-005",
            "SC-001…SC-005",
            "`SC-001` to `SC-005`",
            "**SC-001**..**SC-005**",
        ] {
            let s = spans(line);
            assert_eq!(s.len(), 1, "{line}");
            let covered: Vec<_> = (0..8)
                .filter(|n| s[0].covers(&Key::new(Kind::Sc, n.to_string())))
                .collect();
            assert_eq!(covered, [2, 3, 4], "{line}");
            assert!(!s[0].covers(&Key::new(Kind::Fr, "3")), "{line}");
        }
        for line in [
            "SC-001 and SC-005",
            "SC-001, SC-005",
            "SC-001 → SC-005",
            "SC-001 to FR-005",
            "SC-005 to SC-001",
            "001:SC-001 to 002:SC-005",
            "SC-001 to the SC-005",
        ] {
            assert!(spans(line).is_empty(), "{line}");
        }
    }

    #[test]
    fn ranges_order_suffixes_dots_and_priorities() {
        let covers = |line: &str, id: &str| parse(line, FileRole::Other).spans[0].covers(&key_of_id(id).unwrap());
        assert!(covers("FR-024a through FR-024h", "FR-024c"));
        assert!(!covers("FR-024a through FR-024h", "FR-024"));
        assert!(covers("T010-T012", "T011b"));
        assert!(!covers("T010-T012", "T012a"));
        assert!(covers("FR-1.2 to FR-1.10", "FR-1.9"));
        assert!(!covers("FR-1.2 to FR-1.10", "FR-1"));
        assert!(!covers("US1 to US5", "USP3"));
    }

    #[test]
    fn ranges_keep_their_namespace_place_and_definition_line() {
        let p = parse(
            "- [x] ⚠ see 001:FR-001 to 001:FR-003\n- [ ] T001-T004 x\n",
            FileRole::Tasks,
        );
        let at = |s: &Span| (s.range.start.character, s.range.end.character);
        assert_eq!(p.spans[0].namespace.as_ref().unwrap().0.as_ref(), "001");
        assert_eq!(at(&p.spans[0]), (12, 36));
        // A range counts where its first id is a definition.
        assert_eq!(keys(&p), ["T001"]);
        assert_eq!(at(&p.spans[1]), (6, 15));
    }

    #[test]
    fn qualified_refs_carry_namespace() {
        let p = parse(
            "See 002:FR-3 and 003-photo-albums:Album and 004:SC-001.\n",
            FileRole::Other,
        );
        let got: Vec<_> = p
            .refs
            .iter()
            .map(|r| (r.namespace.as_ref().unwrap().0.to_string(), r.key.display()))
            .collect();
        assert_eq!(
            got,
            [
                ("002".into(), "FR-003".into()),
                ("003-photo-albums".into(), "Album".into()),
                ("004".into(), "SC-001".into())
            ]
        );
    }

    #[test]
    fn mermaid_fences_are_ignored_other_fences_are_not() {
        let src = "```mermaid\nA[FR-001] --> B\n```\n```text\nFR-002\n```\n~~~~ Mermaid\nFR-003\n~~~~\nFR-004\n";
        let p = parse(src, FileRole::Other);
        let got: Vec<_> = p.refs.iter().map(|r| r.key.display()).collect();
        assert_eq!(got, ["FR-002", "FR-004"]);
        assert!(p.is_skipped(1) && p.is_skipped(7) && !p.is_skipped(4));
        // The line after a closing mermaid fence is not skipped.
        assert!(!p.is_skipped(9));
    }

    #[test]
    fn inline_triple_backticks_do_not_open_a_fence() {
        // CommonMark: a backtick fence's info string cannot hold a backtick.
        let src = "Run ```bash``` first.\n```bash``` example\n  ```sh``` too\n- **FR-001**: Defined after it.\n";
        assert_eq!(keys(&parse(src, FileRole::Spec)), ["FR-001"]);
        // A tilde fence's info string may hold backticks; it still opens.
        let src = "~~~ `mermaid`\n- **FR-001**: Inside a fence.\n~~~\n";
        assert!(keys(&parse(src, FileRole::Spec)).is_empty());
    }

    #[test]
    fn definitions_only_count_in_their_template() {
        assert!(parse("- **FR-001**: x\n", FileRole::Tasks).defs.is_empty());
        assert_eq!(parse("- **FR-001**: x\n", FileRole::Tasks).refs.len(), 1);
        assert_eq!(
            keys(&parse("- [ ] CHK001 Is it clear?\n", FileRole::Checklist)),
            ["CHK001"]
        );
    }

    #[test]
    fn data_model_headings() {
        let src = "## Entity: Album\n### 2. `Photo`\n### PhotoAlbum\n## Relationships\n";
        let p = parse(src, FileRole::DataModel);
        let got: Vec<_> = p.defs.iter().map(|d| (d.key.display(), d.tentative)).collect();
        assert_eq!(
            got,
            [
                ("Album".into(), false),
                ("Photo".into(), false),
                ("PhotoAlbum".into(), false),
                ("Relationships".into(), true)
            ]
        );
    }

    #[test]
    fn headings_and_bold_paragraphs_define_ids() {
        let p = parse(
            "### FR-001: Spec validation\n**FR-002: Box Creation**\nFR-003 in prose\n- **FR-01.1**: Dotted\n",
            FileRole::Spec,
        );
        assert_eq!(keys(&p), ["FR-001", "FR-002", "FR-001.1"]);
        assert_eq!(&*p.defs[1].text, "Box Creation");
        assert_eq!(p.refs.len(), 1);
    }

    #[test]
    fn definition_ranges_cover_the_id_or_name() {
        let src =
            "### User Story 2 - Reorder\n### Key Entities\n- **Storage Box**: shelf\n- **`Shelf`**: x\n- [ ] T001 x\n";
        let p = parse(src, FileRole::Spec);
        let cols: Vec<_> = p
            .defs
            .iter()
            .map(|d| (d.key.display(), d.range.start.character, d.range.end.character))
            .collect();
        assert_eq!(
            cols,
            [
                ("US2".into(), 4, 16),
                ("Storage Box".into(), 4, 15),
                ("Shelf".into(), 5, 10)
            ]
        );
        let p = parse("## Entity: Album\n", FileRole::DataModel);
        assert_eq!(
            (p.defs[0].range.start.character, p.defs[0].range.end.character),
            (11, 16)
        );
    }

    #[test]
    fn ids_in_data_model_headings_are_references() {
        // skills_viewer: "### Spec Compliance Models (FR-001)".
        let p = parse("### Spec Compliance Models (FR-001)\n", FileRole::DataModel);
        assert_eq!(p.refs.iter().map(|r| r.key.display()).collect::<Vec<_>>(), ["FR-001"]);
    }

    #[test]
    fn qualified_reference_at_line_start() {
        let p = parse("001:FR-001 opens the line\n", FileRole::Other);
        assert_eq!(p.refs.len(), 1);
        assert_eq!(p.refs[0].range.start.character, 0);
    }

    #[test]
    fn data_model_entity_names_are_identifiers() {
        // A backticked heading must be one identifier; a prefixed one may be words.
        let p = parse(
            "### `two words`\n### `lower`\n## Entity: Storage Box\n### `Photo_Album`\n",
            FileRole::DataModel,
        );
        let got: Vec<_> = p.defs.iter().map(|d| (d.key.display(), d.tentative)).collect();
        assert_eq!(
            got,
            [
                ("two words".into(), true),
                ("lower".into(), true),
                ("Storage Box".into(), false),
                ("Photo_Album".into(), false)
            ]
        );
    }

    #[test]
    fn ids_normalize_by_value() {
        assert_eq!(key_of_id("FR-1"), key_of_id("FR-001"));
        assert_eq!(key_of_id("US-1"), key_of_id("US1"));
        assert_eq!(key_of_id("T0012a").unwrap().display(), "T012a");
        assert_eq!(key_of_id("FR-01.1"), key_of_id("FR-1.1"));
        assert_ne!(key_of_id("FR-01.1"), key_of_id("FR-1"));
    }

    #[test]
    fn non_ascii_prefix_keeps_utf16_ranges() {
        let p = parse("⚠️ 🎯 see FR-001\n", FileRole::Other);
        let r = p.refs[0].range;
        // ⚠ (1) + VS16 (1) + space + 🎯 (2, a surrogate pair) + " see " = 10 units.
        assert_eq!((r.start.character, r.end.character), (10, 16));
    }

    /// Every production in the grammar has a marker in this file or in
    /// `code.rs`, and every marker names a production.
    #[test]
    fn grammar_rules() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/specs/001-ledger-lsp/contracts/grammar");
        let rule = Regex::new(r"(?m)^([a-z][a-z0-9-]*)\s+::=").unwrap();
        let mut rules = std::collections::BTreeSet::new();
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|e| e == "bnf") {
                let src = std::fs::read_to_string(&path).unwrap();
                rules.extend(rule.captures_iter(&src).map(|c| c[1].to_string()));
            }
        }
        let marker = Regex::new(r"// grammar: ([a-z0-9-]+)").unwrap();
        let marked: std::collections::BTreeSet<_> = [include_str!("syntax.rs"), include_str!("code.rs")]
            .iter()
            .flat_map(|src| marker.captures_iter(src).map(|c| c[1].to_string()))
            .collect();
        assert!(rules.len() > 40, "found only {} grammar rules", rules.len());
        let missing: Vec<_> = rules.difference(&marked).collect();
        let unknown: Vec<_> = marked.difference(&rules).collect();
        assert!(
            missing.is_empty(),
            "grammar rules with no implementation marker: {missing:?}"
        );
        assert!(unknown.is_empty(), "markers naming no grammar rule: {unknown:?}");
    }

    /// The same for feature 002's completion prefixes: every production in the
    /// contract's EBNF has a `// completion:` marker in `workspace.rs`.
    #[test]
    fn completion_rules() {
        let contract = include_str!("../specs/002-reference-completion/contracts/completion.md");
        let ebnf = contract
            .split("```ebnf")
            .nth(1)
            .and_then(|s| s.split("```").next())
            .unwrap();
        let rule = Regex::new(r"(?m)^([a-z][a-z0-9-]*)\s+::=").unwrap();
        let rules: std::collections::BTreeSet<_> = rule.captures_iter(ebnf).map(|c| c[1].to_string()).collect();
        let marker = Regex::new(r"// completion: ([a-z0-9-]+)").unwrap();
        let code = include_str!("workspace.rs");
        let marked: std::collections::BTreeSet<_> = marker.captures_iter(code).map(|c| c[1].to_string()).collect();
        assert!(rules.len() >= 5, "found only {} completion rules", rules.len());
        assert_eq!(
            rules, marked,
            "completion EBNF rules and `// completion:` markers differ"
        );
    }
}
