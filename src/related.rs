//! Places that may depend on an entity or a feature and do not cite it (spec
//! 006): a list of suggestions, found by shared words and file names.
//!
//! Each block of the root's Markdown, a list item or a paragraph, is scored
//! with BM25, the usual formula for ranking text by shared words, against the
//! entity's own text and what cites it (research R2). Nothing is kept between requests (research R5).

use std::cell::LazyCell;
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{Arc, LazyLock};

use aho_corasick::{AhoCorasick, MatchKind};
use regex::Regex;

use crate::lsp::Range;
use crate::query::id_of;
use crate::syntax::Kind;
use crate::text;
use crate::walk::{Item, Items, Node, Page};
use crate::workspace::{DefLoc, EntityId, Feature, Workspace};

/// What a word of a citing line weighs, next to 1 for a word of the entity.
const CITING_WORD: f64 = 0.2;
/// What a shared file name weighs.
const FILE: f64 = 0.5;
/// How much more a place in the entity's own feature counts.
const OWN_FEATURE: f64 = 1.5;
/// How much a longer block has to share more, from 0 to 1. The usual 0.75
/// puts headings and other short lines first.
const LENGTH: f64 = 0.5;
/// Shorter blocks say too little to be a place, in bytes.
const SHORT: usize = 25;
/// How many reasons a place gives.
const REASONS: usize = 5;

/// Words that say nothing about what a line is about, as they are compared.
static EVERYDAY: LazyLock<HashSet<&str>> = LazyLock::new(|| {
    let words = "the a an and or of to in for on is it its be by as at with that this from must may not no when then \
                 any each all one if so never has have are was which same only";
    words.split_whitespace().map(stem).collect()
});

/// Every feature has these files, so naming one is not a link.
const COMMON_FILES: [&str; 10] = [
    "spec.md",
    "plan.md",
    "tasks.md",
    "research.md",
    "data-model.md",
    "quickstart.md",
    "requirements.md",
    "README.md",
    "CLAUDE.md",
    "package.json",
];

/// An id as a reference writes it, with its namespace. Sharing one is a
/// citation or a coincidence.
static ID: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?:\b\d+(?:-[\w-]+)?:)?\b(?:N?FR|SC|CHK|T|US)-?\d+[a-z]?\b").unwrap());

/// A file name, with or without its directories.
static FILE_NAME: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"[\w@.-]*[\w-]\.(?:tsx?|jsx?|mjs|vue|py|rs|go|java|kt|cs|rb|php|swift|c|h|cpp|sh|css|scss|html",
        r"|json|ya?ml|toml|sql|bnf|lua|xml|properties|proto|tf|md)\b"
    ))
    .unwrap()
});

/// Why a place is listed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reason {
    File(String),
    Word(String),
    Number(String),
}

impl Reason {
    /// What is shared, as the place writes it.
    pub fn text(&self) -> &str {
        match self {
            Reason::File(text) | Reason::Word(text) | Reason::Number(text) => text,
        }
    }
}

/// An item that may be related (data-model.md, Place).
pub struct Place {
    pub item: Item,
    /// The best line of its best block, without the blanks around it.
    pub range: Range,
    /// What it relates to: the start, or for a feature the best match in it.
    pub to: EntityId,
    /// Strongest first; never empty.
    pub reasons: Vec<Reason>,
}

impl Place {
    /// The reasons in words. With `whole`, the start is a feature, so what in
    /// it the place relates to comes first.
    pub fn why(&self, ws: &Workspace, whole: bool) -> String {
        let (files, shared): (Vec<&Reason>, _) = self.reasons.iter().partition(|r| matches!(r, Reason::File(_)));
        let text = |reasons: Vec<&Reason>, says: &str| {
            let each: Vec<&str> = reasons.into_iter().map(Reason::text).collect();
            (!each.is_empty()).then(|| format!("{says}: {}", each.join(", ")))
        };
        let reasons = [text(files, "names the same file"), text(shared, "shares")];
        let reasons = reasons.into_iter().flatten().collect::<Vec<_>>().join("; ");
        match whole {
            true => format!("relates to {}\t{reasons}", id_of(ws, &self.to)),
            false => reasons,
        }
    }
}

/// The words and file names to look for.
#[derive(Default)]
struct Terms {
    ids: HashMap<String, usize>,
    /// For each term, the entities that have it and what it weighs there.
    wanted: Vec<Vec<(usize, f64)>>,
}

impl Terms {
    /// Adds `term` for `entity`, unless it has it already.
    fn want(&mut self, term: &str, entity: usize, weight: f64) {
        let next = self.wanted.len();
        let id = *self.ids.entry(term.to_string()).or_insert(next);
        if id == next {
            self.wanted.push(vec![]);
        }
        let of = &mut self.wanted[id];
        if of.last().is_none_or(|(e, _)| *e != entity) {
            of.push((entity, weight));
        }
    }
}

/// A block that has a wanted term.
struct Block<'a> {
    /// Its document, by its place among those searched.
    doc: usize,
    /// Its first line.
    no: u32,
    /// The line on which the item that holds it starts.
    item: u32,
    text: &'a str,
    /// How many words it has.
    len: usize,
    /// Each term it has, and how often. File names come after the words.
    terms: Vec<(usize, u32)>,
}

impl Block<'_> {
    /// The lines it has.
    fn lines(&self) -> impl Iterator<Item = u32> {
        self.no..=self.no + self.text.matches('\n').count() as u32
    }
}

/// The blocks of `text`, each with its first line: a paragraph or a list item
/// with the lines it wraps to, or else a line.
fn blocks(text: &str) -> impl Iterator<Item = (u32, &str)> {
    let is_fence = |l: &str| l.starts_with("```") || l.starts_with("~~~");
    let is_alone = move |l: &str| l.is_empty() || l.starts_with(['#', '|']) || is_fence(l);
    let is_item = |l: &str| {
        let l = l.trim_start_matches(|c: char| c.is_ascii_digit());
        ["- ", "* ", "+ ", ". ", ") ", "**"].iter().any(|m| l.starts_with(m))
    };
    let mut rest = (0..).zip(text.split_inclusive('\n')).peekable();
    let (mut at, mut fenced) = (0, false);
    std::iter::from_fn(move || {
        let (no, line) = rest.next()?;
        let from = at;
        at += line.len();
        fenced ^= is_fence(line.trim_start());
        if !fenced && !is_alone(line.trim()) {
            while let Some((_, more)) = rest.next_if(|(_, l)| !is_alone(l.trim()) && !is_item(l.trim_start())) {
                at += more.len();
            }
        }
        Some((no, text[from..at].trim()))
    })
}

/// Calls `f` with each word and number of `line`, as it is written and as it
/// is compared. Names such as `phaseDispatched` are two words; ids and single
/// letters are none.
fn words<'a>(line: &'a str, mut f: impl FnMut(&'a str, &str)) {
    #[derive(Clone, Copy, PartialEq)]
    enum Class {
        Lower,
        Upper,
        Digit,
        Other,
    }
    let class = |c: char| match c {
        _ if c.is_numeric() => Class::Digit,
        _ if c.is_uppercase() => Class::Upper,
        _ if c.is_alphabetic() => Class::Lower,
        _ => Class::Other,
    };
    let mut lower = String::new();
    let mut emit = |word: &'a str| {
        if word.chars().nth(1).is_none() {
            return;
        }
        lower.clear();
        if word.is_ascii() {
            lower.push_str(word);
            lower.make_ascii_lowercase();
        } else {
            lower.extend(word.chars().flat_map(char::to_lowercase));
        }
        f(word, stem(&lower));
    };
    // Most lines have no digit, so no id.
    let digit = line.bytes().any(|b| b.is_ascii_digit());
    let mut ids = digit.then(|| ID.find_iter(line)).into_iter().flatten().peekable();
    let (mut start, mut last) = (None, Class::Other);
    for (at, c) in line.char_indices() {
        while ids.next_if(|id| id.end() <= at).is_some() {}
        let now = match ids.peek() {
            Some(id) if id.start() <= at => Class::Other,
            _ => class(c),
        };
        let same = now == last || (last, now) == (Class::Upper, Class::Lower);
        if !same && let Some(from) = start.take() {
            emit(&line[from..at]);
        }
        if now != Class::Other && start.is_none() {
            start = Some(at);
        }
        last = now;
    }
    if let Some(from) = start {
        emit(&line[from..]);
    }
}

/// `word` without its endings, so that `file`, `files` and `filing` are one,
/// and `validate`, `validator` and `validation`.
fn stem(word: &str) -> &str {
    const FORMS: [&str; 5] = ["ing", "ed", "es", "s", "e"];
    const FAMILY: [&str; 20] = [
        "ization", "ation", "ativ", "ator", "abl", "ibl", "ility", "ity", "ion", "iv", "iz", "i", "or", "er", "ment",
        "ly", "al", "at", "ic", "y",
    ];
    let cut = |word: &'_ str, endings: &[&str], left: usize| {
        let mut cut = endings.iter().filter_map(|e| Some(word.strip_suffix(e)?.len()));
        cut.find(|n| word[..*n].chars().count() >= left).unwrap_or(word.len())
    };
    let word = match word.ends_with("ss") {
        true => word,
        false => &word[..cut(word, &FORMS, 2)],
    };
    &word[..cut(word, &FAMILY, 4)]
}

/// The names of the files that `line` names, without their directories.
fn files(line: &str) -> impl Iterator<Item = &str> {
    FILE_NAME
        .find_iter(line)
        .map(|m| m.as_str())
        .filter(|f| !COMMON_FILES.contains(f))
}

/// Finds the wanted file names in a line.
struct Files {
    names: AhoCorasick,
    /// The term of each name.
    terms: Vec<usize>,
}

impl Files {
    fn find<'a>(&'a self, line: &'a str) -> impl Iterator<Item = (usize, &'a str)> {
        let part = |c: char| c.is_alphanumeric() || matches!(c, '_' | '-');
        let whole = move |m: &aho_corasick::Match| {
            !line[..m.start()].ends_with(|c| part(c) || matches!(c, '.' | '@')) && !line[m.end()..].starts_with(part)
        };
        let found = self.names.find_iter(line).filter(whole);
        found.map(|m| (self.terms[m.pattern().as_usize()], &line[m.range()]))
    }
}

/// A line of a document.
type At = (Arc<Path>, u32);

/// What one pass over some documents finds.
#[derive(Default)]
struct Scan<'a> {
    /// The blocks that have a wanted term.
    blocks: Vec<Block<'a>>,
    /// How many blocks were read, and how many words they have.
    searched: usize,
    length: usize,
    /// How many blocks have each term.
    with: Vec<u32>,
}

impl<'a> Scan<'a> {
    fn of(ws: &'a Workspace, paths: &[(usize, &'a Path)], wanted: &Terms, names: &Files, terms: usize) -> Self {
        let mut scan = Scan {
            with: vec![0; terms],
            ..Default::default()
        };
        for &(doc, path) in paths {
            // The outline is only made for a document that has a term.
            let page = LazyCell::new(|| Page::new(ws, path));
            for (no, text) in blocks(ws.text(path).unwrap_or("")) {
                if text.len() <= SHORT {
                    continue;
                }
                let (mut len, mut terms) = (0, vec![]);
                let mut add = |term| match terms.iter_mut().find(|(t, _)| *t == term) {
                    Some((_, n)) => *n += 1,
                    None => terms.push((term, 1)),
                };
                words(text, |_, word| {
                    len += 1;
                    if let Some(&term) = wanted.ids.get(word) {
                        add(term);
                    }
                });
                names.find(text).for_each(|(term, _)| add(term));
                scan.searched += 1;
                scan.length += len;
                terms.iter().for_each(|(term, _)| scan.with[*term] += 1);
                if !terms.is_empty() {
                    let item = page.as_ref().map_or(no, |p| p.item_line(no));
                    scan.blocks.push(Block {
                        doc,
                        no,
                        item,
                        text,
                        len,
                        terms,
                    });
                }
            }
        }
        scan
    }

    /// This pass and the one over the documents after these.
    fn and(mut self, next: Self) -> Self {
        self.blocks.extend(next.blocks);
        self.searched += next.searched;
        self.length += next.length;
        self.with.resize(next.with.len(), 0);
        self.with.iter_mut().zip(next.with).for_each(|(n, more)| *n += more);
        self
    }
}

/// An item's best block for one entity.
#[derive(Clone, Copy)]
struct Best {
    score: f64,
    entity: usize,
    block: usize,
}

impl Best {
    /// The higher score first, then the earlier block and entity.
    fn before(&self, other: &Self) -> Ordering {
        let score = other.score.total_cmp(&self.score);
        score.then((self.block, self.entity).cmp(&(other.block, other.entity)))
    }
}

/// What a request is about.
struct Asked {
    entities: Vec<EntityId>,
    /// The feature to leave out, when the start is one.
    outside: Option<Arc<Path>>,
    words: Terms,
    files: Terms,
    /// The entities' own text, by file and first line.
    starts: HashSet<At>,
    /// The same, and the items that cite them.
    known: HashSet<At>,
    /// Lines of sections that cite it.
    citing: HashSet<At>,
}

impl Asked {
    fn new(items: &mut Items, start: &Node) -> Option<Self> {
        let ws = items.ws;
        let (entities, outside) = match start {
            Node::Entity(id) => (vec![id.clone()], None),
            Node::Feature(dir) => {
                let ids = ws.ids(ws.feature_at(&dir.to_string_lossy())?);
                let mut ids: Vec<EntityId> = ids.iter().map(|d| (d.feature.clone(), d.def.key.clone())).collect();
                ids.dedup();
                (ids, Some(dir.clone()))
            }
            Node::Section | Node::Code => return None,
        };
        let defs = entities.iter().flat_map(|(dir, key)| ws.defs_of(dir, key));
        let starts: HashSet<At> = defs
            .map(|d| (d.path.as_path().into(), d.def.range.start.line))
            .collect();
        let mut asked = Asked {
            entities,
            outside,
            words: Terms::default(),
            files: Terms::default(),
            known: starts.clone(),
            starts,
            citing: HashSet::new(),
        };
        let citing = asked.citations(ws)?;
        for (i, citing) in citing.into_iter().enumerate() {
            asked.add(items, i, citing);
        }
        Some(asked)
    }

    /// For each entity, the places that cite it.
    fn citations(&self, ws: &Workspace) -> Option<Vec<Vec<At>>> {
        let mut found = vec![vec![]; self.entities.len()];
        let Some(dir) = &self.outside else {
            let (dir, key) = &self.entities[0];
            let root = &ws.feature_at(&dir.to_string_lossy())?.root;
            let cited = ws.citations(root, &[(dir.clone(), key.clone())].into());
            found[0] = cited
                .iter()
                .map(|c| (c.path.as_path().into(), c.range.start.line))
                .collect();
            return Some(found);
        };
        let feature = ws.feature_at(&dir.to_string_lossy())?;
        let at: HashMap<_, usize> = self.entities.iter().enumerate().map(|(i, (_, k))| (k, i)).collect();
        for (c, key) in ws.citations_into(feature).0 {
            found[at[key]].push((c.path.into(), c.range.start.line));
        }
        for path in ws.files_of(feature) {
            let path: Arc<Path> = path.into();
            for (range, defs, _) in ws.cited_in(&path) {
                for d in defs.iter().filter(|d| d.feature == feature.dir) {
                    found[at[&d.def.key]].push((path.clone(), range.start.line));
                }
            }
        }
        Some(found)
    }

    /// Adds what to look for from the entity `i` and what cites it.
    fn add(&mut self, items: &mut Items, i: usize, mut citing: Vec<At>) {
        let ws = items.ws;
        let (dir, key) = self.entities[i].clone();
        for d in ws.defs_of(&dir, &key) {
            for line in items.lines_of(&d.path, d.def.range.start.line) {
                self.want(line, i, 1.0);
            }
        }
        citing.sort();
        citing.dedup();
        for (path, line) in citing {
            // Code cites, but is not searched and says little in words.
            let Some(at) = items.item_line(&path, line) else {
                continue;
            };
            // One of the entities speaks for itself.
            if self.starts.contains(&(path.clone(), at)) {
                continue;
            }
            if items.is_entity(&path, line) {
                for line in items.lines_of(&path, at) {
                    files(line).for_each(|f| self.files.want(f, i, FILE));
                }
                self.known.insert((path.clone(), at));
            }
            self.want(items.line(&path, line), i, CITING_WORD);
            self.citing.insert((path, line));
        }
    }

    fn want(&mut self, line: &str, entity: usize, weight: f64) {
        words(line, |_, word| {
            if !EVERYDAY.contains(word) {
                self.words.want(word, entity, weight);
            }
        });
        files(line).for_each(|f| self.files.want(f, entity, FILE));
    }
}

/// Every place that may be related to `start`, an entity or a feature: how
/// many there are, and the first `limit`, best first.
pub fn related(ws: &Workspace, start: &Node, limit: usize) -> (Vec<Place>, usize) {
    let mut items = Items::new(ws);
    let Some(asked) = Asked::new(&mut items, start) else {
        return (vec![], 0);
    };
    let first = asked.words.wanted.len();
    let wanted: Vec<&Vec<(usize, f64)>> = asked.words.wanted.iter().chain(&asked.files.wanted).collect();
    let (names, terms): (Vec<&String>, Vec<usize>) = asked.files.ids.iter().map(|(n, id)| (n, first + id)).unzip();
    let names = AhoCorasick::builder()
        .match_kind(MatchKind::LeftmostLongest)
        .build(names);
    let Ok(names) = names else { return (vec![], 0) };
    let names = Files { names, terms };

    let Some(root) = asked
        .entities
        .first()
        .and_then(|(dir, _)| ws.feature_at(&dir.to_string_lossy()))
    else {
        return (vec![], 0);
    };
    let mut paths: Vec<&Path> = ws.paths_in_root(&root.root).collect();
    paths.retain(|p| p.extension().is_some_and(|e| e == "md"));
    paths.retain(|p| asked.outside.as_ref().is_none_or(|dir| !p.starts_with(dir)));
    paths.sort();
    let docs: Vec<(usize, &Path)> = paths.iter().copied().enumerate().collect();
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    let share = docs.len().div_ceil(threads).max(1);
    let found = std::thread::scope(|s| {
        let scan = |docs| Scan::of(ws, docs, &asked.words, &names, wanted.len());
        let each: Vec<_> = docs.chunks(share).map(|c| s.spawn(move || scan(c))).collect();
        let joined = each.into_iter().map(|t| t.join().expect("reading text does not panic"));
        joined.fold(Scan::default(), Scan::and)
    });
    let Scan {
        blocks,
        searched,
        length,
        with,
    } = found;

    // A term that few blocks have says more.
    let average = length as f64 / searched.max(1) as f64;
    let rarity = |with: &u32| {
        let n = f64::from(*with);
        (1.0 + (searched as f64 - n + 0.5) / (n + 0.5)).ln()
    };
    let rarity: Vec<f64> = with.iter().map(rarity).collect();
    // What a term adds to a block's score, before its weight.
    let part = |block: &Block, term: usize, n: u32| {
        if term >= first {
            return rarity[term];
        }
        let n = f64::from(n);
        rarity[term] * n * 2.2 / (n + 1.2 * (1.0 - LENGTH + LENGTH * block.len as f64 / average))
    };

    // Each block's best entity, and of each item the best block.
    // The entities all belong to one feature.
    let own = |p: &&Path| {
        ws.loc(p)
            .is_some_and(|l| l.feature.as_ref() == Some(&asked.entities[0].0))
    };
    let own: Vec<bool> = paths.iter().map(own).collect();
    let at = |set: &HashSet<At>| -> HashSet<(usize, u32)> {
        let doc = |p: &Path| paths.binary_search(&p).ok();
        set.iter().filter_map(|(p, no)| Some((doc(p)?, *no))).collect()
    };
    let (known, citing) = (at(&asked.known), at(&asked.citing));
    let mut best: HashMap<(usize, u32), Best> = HashMap::new();
    let mut of: Vec<(f64, u32, bool)> = vec![(0.0, 0, false); asked.entities.len()];
    let mut touched: Vec<usize> = Vec::new();
    for (b, block) in blocks.iter().enumerate() {
        let cites = || block.lines().any(|no| citing.contains(&(block.doc, no)));
        if known.contains(&(block.doc, block.item)) || cites() {
            continue;
        }
        for &(term, n) in &block.terms {
            let whole = part(block, term, n);
            for &(entity, weight) in wanted[term] {
                let (score, shared, file) = &mut of[entity];
                if *shared == 0 {
                    touched.push(entity);
                }
                *score += weight * whole;
                *shared += 1;
                *file |= term >= first;
            }
        }
        let mut found: Option<Best> = None;
        for entity in touched.drain(..) {
            let (mut score, shared, file) = std::mem::take(&mut of[entity]);
            if shared < 2 && !file {
                continue;
            }
            if own[block.doc] {
                score *= OWN_FEATURE;
            }
            let this = Best {
                score,
                entity,
                block: b,
            };
            if found.is_none_or(|f| this.before(&f).is_lt()) {
                found = Some(this);
            }
        }
        let Some(found) = found else { continue };
        let slot = best.entry((block.doc, block.item)).or_insert(found);
        if found.before(slot).is_lt() {
            *slot = found;
        }
    }
    let mut best: Vec<Best> = best.into_values().collect();
    best.sort_by(Best::before);
    let total = best.len();

    let place = |Best { entity, block, .. }: Best| {
        let block = &blocks[block];
        let path = paths[block.doc];
        // What this block shares with the entity, by what it adds.
        let mut parts: Vec<(f64, usize)> = Vec::new();
        for &(term, n) in &block.terms {
            let weight = wanted[term].iter().find(|(e, _)| *e == entity);
            parts.extend(weight.map(|(_, w)| (w * part(block, term, n), term)));
        }
        parts.sort_by(|a, b| b.0.total_cmp(&a.0));
        // Each term as it is first written, and the line that shares most.
        let mut written: HashMap<usize, &str> = HashMap::new();
        let mut most = (0.0, block.no, "");
        for (no, line) in block.lines().zip(text::lines(block.text)) {
            let mut here = HashSet::new();
            words(line, |word, stem| {
                if let Some(&term) = asked.words.ids.get(stem) {
                    written.entry(term).or_insert(word);
                    here.insert(term);
                }
            });
            names.find(line).for_each(|(term, name)| {
                written.entry(term).or_insert(name);
                here.insert(term);
            });
            let shared = parts.iter().filter(|(_, term)| here.contains(term));
            let shared: f64 = shared.map(|(adds, _)| adds).sum();
            if shared > most.0 {
                most = (shared, no, line.trim());
            }
        }
        let (_, no, line) = most;
        let raw = text::lines(ws.text(path)?).nth(no as usize)?;
        let from = raw.len() - raw.trim_start().len();
        let range = text::range(no, raw, from, from + line.len());
        let reason = |(_, term): &(f64, usize)| {
            let text = written[term].to_string();
            match () {
                _ if *term >= first => Reason::File(text),
                _ if text.starts_with(char::is_numeric) => Reason::Number(text),
                _ => Reason::Word(text),
            }
        };
        Some(Place {
            item: items.containing(path, range)?,
            range,
            to: asked.entities[entity].clone(),
            reasons: parts.iter().take(REASONS).map(reason).collect(),
        })
    };
    (best.into_iter().take(limit).filter_map(place).collect(), total)
}

/// What says that a name is gone (FR-011).
const GONE: &str = "(?:legacy|deprecated|retired?|superseded|removed)";

/// `retired node ids (`a`, `b`)`, or `a` with `is`, `are`, `was` or `were` and
/// one of the words. The names are in the groups, and what is between the word
/// and the name is in the first (research R7).
static CALLED_GONE: LazyLock<Regex> = LazyLock::new(|| {
    let names = "((?:`[^`]+`(?:, and |, | and | or |/)?)+)";
    let before = format!(r"\b{GONE}((?:\s+[\w-]+){{0,3}})\s+\(?{names}");
    let after = format!(r"{names}(?:\s+[\w-]+){{0,2}}?\s+(?:is|are|was|were)\s+(?:now\s+)?{GONE}\b");
    Regex::new(&format!("(?i){before}|{after}")).unwrap()
});

static SAYS_GONE: LazyLock<Regex> = LazyLock::new(|| Regex::new(&format!(r"(?i)\b{GONE}\b")).unwrap());

/// `never removed`, `not yet deprecated`.
static DENIED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(&format!(r"(?i)\b(?:never|not|no|cannot|\w+n't)\s+(?:\w+\s+)?{GONE}\b")).unwrap());

/// `removed from `a`` says nothing about `a`.
const RELATES: [&str; 14] = [
    "from", "in", "by", "to", "with", "when", "for", "of", "on", "at", "and", "because", "via", "into",
];

/// The names in backticks on `line`, and where. File names and ids are none.
fn names(line: &str) -> impl Iterator<Item = (usize, &str)> {
    let mut parts = line.split('`').scan(0, |at, part| {
        let start = *at;
        *at += part.len() + 1;
        Some((start, part))
    });
    std::iter::from_fn(move || {
        parts.next()?;
        parts.next()
    })
    .filter(|(_, n)| {
        let whole = |r: &Regex| r.find(n).is_some_and(|m| m.end() == n.len());
        !n.is_empty() && !n.contains('/') && !whole(&FILE_NAME) && !whole(&ID)
    })
}

/// The names that `line` calls gone, and where they are.
fn called_gone(line: &str) -> Vec<(usize, &str)> {
    // Most lines have no name.
    if !line.contains('`') || DENIED.is_match(line) {
        return vec![];
    }
    let said = CALLED_GONE.captures_iter(line).filter(|c| {
        let mut between = c.get(1).map_or("", |m| m.as_str()).split_whitespace();
        !between.any(|w| RELATES.iter().any(|r| w.eq_ignore_ascii_case(r)))
    });
    let said = said.filter_map(|c| c.get(2).or(c.get(3)));
    said.flat_map(|m| names(m.as_str()).map(move |(at, n)| (m.start() + at, n)))
        .collect()
}

/// An item that names something a later feature calls gone (data-model.md,
/// Expired item).
pub struct Expired<'a> {
    pub item: Item,
    /// Where it has the name.
    pub range: Range,
    pub name: &'a str,
    /// The later line, from the name.
    pub said: (&'a Path, Range),
}

/// The requirements, criteria, stories and data-model entities that may have
/// expired, by place (FR-011). A story is judged by its title and an entity by
/// its name: the everyday field names in its table mean something else elsewhere.
pub fn expired(ws: &Workspace) -> Vec<Expired<'_>> {
    let mut gone: HashMap<&str, Vec<(&Feature, &Path, Range)>> = HashMap::new();
    for f in ws.features().filter(|f| f.number.is_some()) {
        for path in ws.files_of(f) {
            for (no, line) in (0..).zip(text::lines(ws.text(path).unwrap_or(""))) {
                for (at, name) in called_gone(line) {
                    let range = text::range(no, line, at, at + name.len());
                    gone.entry(name).or_default().push((f, path, range));
                }
            }
        }
    }
    let mut items = Items::new(ws);
    let mut out = Vec::new();
    for f in ws.features() {
        for d in ws.ids(f) {
            if matches!(d.def.key.kind, Kind::Task | Kind::Check) {
                continue;
            }
            let first = d.def.range.start.line;
            let own = match d.def.key.kind {
                Kind::Story | Kind::Entity => vec![(first, items.line(&d.path, first))],
                _ => items.lines_at(&d.path, first),
            };
            let mut seen = HashSet::new();
            for (no, line) in own {
                for (at, name) in named(d, line) {
                    let later = gone.get(name).into_iter().flatten().filter(|(g, ..)| is_later(g, f));
                    let Some((_, path, range)) = later.min_by_key(|(g, path, r)| (order(g), *path, r.start)) else {
                        continue;
                    };
                    // It may say itself that the name is gone.
                    if SAYS_GONE.is_match(line) || !seen.insert(name) {
                        continue;
                    }
                    let at = text::range(no, line, at, at + name.len());
                    out.extend(items.containing(&d.path, at).map(|item| Expired {
                        item,
                        range: at,
                        name,
                        said: (path, *range),
                    }));
                }
            }
        }
    }
    out.sort_by(|a, b| (&a.item.path, a.range.start).cmp(&(&b.item.path, b.range.start)));
    out
}

/// The names on `line` of `d`. An entity's own name needs no backticks.
fn named<'a>(d: &DefLoc, line: &'a str) -> Vec<(usize, &'a str)> {
    if d.def.key.kind != Kind::Entity {
        return names(line).collect();
    }
    let col = |c| text::byte_of_col(line, c);
    let (from, to) = (col(d.def.range.start.character), col(d.def.range.end.character));
    vec![(from, &line[from..to])]
}

/// Where a feature is among those of its root: its number, and for a date the
/// time after it. `None` if it has no number.
fn order(f: &Feature) -> Option<(u64, u64)> {
    let mut parts = f.name.split('-');
    let is_date = parts.next().is_some_and(|date| date.len() == 8);
    let time = parts.next().filter(|t| is_date && t.len() == 6);
    Some((f.number?, time.and_then(|t| t.parse().ok()).unwrap_or(0)))
}

fn is_later(a: &Feature, b: &Feature) -> bool {
    a.root == b.root && order(b).is_some_and(|b| order(a).is_some_and(|a| a > b))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn compared(line: &str) -> Vec<String> {
        let mut out = vec![];
        words(line, |_, w| out.push(w.to_string()));
        out
    }

    #[test]
    fn names_are_split_and_ids_and_single_letters_dropped() {
        assert_eq!(
            compared("- [ ] T012 [P] [US3] emit phaseDispatched"),
            ["emit", "phas", "dispatch"]
        );
        assert_eq!(
            compared("See 001:FR-009 within 300 ms, HTTPServer v2"),
            ["se", "within", "300", "ms", "httpserv"]
        );
        assert_eq!(compared("naïve Größe — ok"), ["naïv", "größ", "ok"]);
    }

    #[test]
    fn names_are_called_gone_by_a_word_beside_them() {
        let gone = |line: &str| -> Vec<String> { called_gone(line).into_iter().map(|(_, n)| n.into()).collect() };
        for (line, names) in [
            (
                "Drop retired node ids (`load-a`, `draft-b`) from `order`",
                &["load-a", "draft-b"][..],
            ),
            (
                "Legacy files (`transitions`, `active`) go through `f` first",
                &["transitions", "active"],
            ),
            ("remove the picker, retire `workflow.selected`", &["workflow.selected"]),
            ("`status` is now deprecated", &["status"]),
            ("The `a` and `b` fields were removed", &["a", "b"]),
            // Something else is gone, or nothing is.
            ("The option was removed from `settings`", &[]),
            ("`journal` is never removed", &[]),
            ("not yet deprecated: `status`", &[]),
            ("the removed `old.ts`, `src/old` and `FR-001`", &[]),
            ("`status` replaces the legacy field", &[]),
            ("an unclosed ` removed", &[]),
        ] {
            assert_eq!(gone(line), names, "{line}");
        }
    }

    #[test]
    fn one_word_in_its_common_forms_is_the_same() {
        for forms in [
            ["file", "files"],
            ["store", "stored"],
            ["process", "processes"],
            ["cache", "caching"],
            ["phase", "phases"],
            ["validate", "validation"],
            ["validator", "validated"],
            ["authorize", "authorization"],
            ["entity", "entities"],
        ] {
            assert_eq!(stem(forms[0]), stem(forms[1]), "{forms:?}");
        }
        assert_eq!(stem("us"), "us");
    }

    #[test]
    fn a_wrapped_item_is_one_block_and_a_table_row_is_one() {
        let text = "# Title\nOne\ntwo.\n\n- [ ] T001 Read\n  the file\n  - Below\n| a |\n| b |\n```sh\nls\npwd\n```\n**Bold**: x\n";
        let found: Vec<_> = blocks(text).filter(|(_, t)| !t.is_empty()).collect();
        let want = [
            (0, "# Title"),
            (1, "One\ntwo."),
            (4, "- [ ] T001 Read\n  the file"),
            (6, "- Below"),
            (7, "| a |"),
            (8, "| b |"),
            (9, "```sh"),
            (10, "ls"),
            (11, "pwd"),
            (12, "```"),
            (13, "**Bold**: x"),
        ];
        assert_eq!(found, want);
    }

    #[test]
    fn file_names_lose_their_directories_and_common_ones_are_no_link() {
        let line = "Edit `src/a/store.rs`, plan.md and tests/store.test.ts.";
        assert_eq!(files(line).collect::<Vec<_>>(), ["store.rs", "store.test.ts"]);
    }
}
