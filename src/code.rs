//! Where references count in code files: comments and string literals.
//!
//! A code file is parsed with its language's tree-sitter grammar and every
//! byte outside its citation regions is masked to a space, so that
//! [`crate::syntax`]'s scanner reads what is left (spec 003, research R6).
//! File types and node kinds are data from
//! `specs/003-code-references/contracts/code-regions.md`.

use std::ops::Range;
use std::path::Path;
use std::sync::LazyLock;

use regex::bytes::Regex;
use tree_sitter::{Node, Parser};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    TypeScript,
    Tsx,
}

/// The node kinds of a language's grammar that bound its citation regions.
struct Kinds {
    comments: &'static [&'static str],
    strings: &'static [&'static str],
    interpolations: &'static [&'static str],
}

impl Language {
    /// The language of a listed file type, by file name.
    pub fn of(path: &Path) -> Option<Language> {
        match path.extension()?.to_str()? {
            "ts" | "mts" | "cts" => Some(Language::TypeScript),
            "tsx" => Some(Language::Tsx),
            _ => None,
        }
    }

    fn grammar(self) -> tree_sitter::Language {
        match self {
            Language::TypeScript => tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
            Language::Tsx => tree_sitter_typescript::LANGUAGE_TSX.into(),
        }
    }

    fn kinds(self) -> Kinds {
        match self {
            Language::TypeScript | Language::Tsx => Kinds {
                comments: &["comment"],
                strings: &["string", "template_string"],
                interpolations: &["template_substitution"],
            },
        }
    }
}

/// What every reference starts with (`syntax::REF`), as bytes and with ASCII
/// word boundaries: a file that doesn't match cites nothing (research R8).
static CITES: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?-u)\b(?:(?:N?FR|SC)-[0-9]|US-?P?[0-9]|User Story[ \t]+P?[0-9]",
        r"|T[0-9]{3}|CHK[0-9]{3}|[0-9]{3,}(?:-[a-z0-9]+)*:[A-Z]|contracts/)",
    ))
    .unwrap()
});

/// Whether `text` can hold a reference, before the cost of parsing it.
pub fn may_cite(text: &str) -> bool {
    CITES.is_match(text.as_bytes())
}

/// A code file with only its citation regions left.
pub struct Masked {
    /// The file's text with every byte outside the regions replaced by a
    /// space. Lengths and line breaks are those of the file.
    pub text: String,
    /// The regions that are strings, in order.
    pub strings: Vec<Range<usize>>,
}

/// Leaves only the citation regions of `text`. A file that isn't valid in its
/// language keeps the regions its grammar recovers.
// grammar: code-file
pub fn mask(language: Language, text: &str) -> Masked {
    let mut parser = Parser::new();
    parser
        .set_language(&language.grammar())
        .expect("the bundled grammar fits the tree-sitter version");
    let tree = parser.parse(text, None).expect("a parser with a language");

    let mut masked: Vec<u8> = text
        .bytes()
        .map(|b| if matches!(b, b'\n' | b'\r') { b } else { b' ' })
        .collect();
    let blank = masked.clone();
    let mut strings = Vec::new();
    regions(tree.root_node(), &language.kinds(), &mut |range, region| {
        let from = if region == Region::Interpolation {
            &blank
        } else {
            text.as_bytes()
        };
        masked[range.clone()].copy_from_slice(&from[range.clone()]);
        if region == Region::String {
            strings.push(range);
        }
    });
    Masked {
        text: String::from_utf8(masked).expect("nodes begin and end between characters"),
        strings,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Region {
    Comment,
    String,
    /// Code inside a string, reported after the string.
    Interpolation,
}

/// Calls `mark` with each region under `root`, in order.
fn regions(root: Node, kinds: &Kinds, mark: &mut impl FnMut(Range<usize>, Region)) {
    let mut cursor = root.walk();
    // The depth of the string the cursor is in, if any.
    let mut string: Option<u32> = None;
    loop {
        let node = cursor.node();
        let kind = node.kind();
        let descend = if string.is_some() {
            // grammar: interpolation
            let interpolation = kinds.interpolations.contains(&kind);
            if interpolation {
                mark(node.byte_range(), Region::Interpolation);
            }
            !interpolation
        // grammar: citation-region
        // grammar: comment-region
        } else if kinds.comments.contains(&kind) {
            mark(node.byte_range(), Region::Comment);
            false
        // grammar: string-region
        } else if kinds.strings.contains(&kind) {
            mark(node.byte_range(), Region::String);
            string = Some(cursor.depth());
            true
        } else {
            true
        };
        if descend && cursor.goto_first_child() {
            continue;
        }
        loop {
            if string == Some(cursor.depth()) {
                string = None;
            }
            if cursor.goto_next_sibling() {
                break;
            }
            if !cursor.goto_parent() {
                return;
            }
        }
    }
}
