# Grammars

These are island grammars in W3C-style EBNF (the notation of the XML spec):
`::=` defines, `|` alternates, `?` `*` `+` repeat, `[...]` is a character
class, `"..."` is a literal, and `/* */` is a comment.

A SpecKit document is Markdown. Apart from `code.bnf`, the grammars describe only the lines that
define or reference SpecKit entities. Every other line matches `other-line`
and is ignored. Lines inside a fenced ```` ```mermaid ```` block never match
anything but `fence-body`.

| File | Applies to | Defines |
| --- | --- | --- |
| [`common.bnf`](common.bnf) | every indexed `.md` file | lines, fences, layout |
| [`references.bnf`](references.bnf) | every indexed `.md` file | entity ids and references |
| [`spec.bnf`](spec.bnf) | `specs/<feature>/spec.md` or `*.spec.md` | FR, NFR, SC, user stories, key entities |
| [`tasks.bnf`](tasks.bnf) | `specs/<feature>/tasks.md` | tasks and their parent stories |
| [`checklist.bnf`](checklist.bnf) | `specs/<feature>/checklists/*.md` | checklist items |
| [`data-model.bnf`](data-model.bnf) | `specs/<feature>/data-model.md` | entities |
| [`code.bnf`](code.bnf) | code files of the types in [spec 003's contract](../../../003-code-references/contracts/code-regions.md) | nothing; says where references count |

The templates these grammars follow are from
[github/spec-kit](https://github.com/github/spec-kit/tree/ef49c03881f773da55019f50bc41156a6334ec43/templates)
at `ef49c03`. The parsers in [`src/syntax.rs`](../../../../src/syntax.rs) and
[`src/code.rs`](../../../../src/code.rs) implement them. Each grammar rule that the parser implements has a matching
`// grammar: <rule>` marker next to the code, and `cargo test grammar_rules`
fails if a rule defined here has no marker, or a marker names no rule.
