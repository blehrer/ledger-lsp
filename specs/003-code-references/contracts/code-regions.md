# Contract: Code Files and Citation Regions

What spec 003 recognizes outside Markdown: which files are code files, where
references count in them, and what the editors attach to. References inside
a region take exactly the forms of 001's
[`references.bnf`](../../001-ledger-lsp/contracts/grammar/references.bnf)
(FR-001). This contract only says *where* they count.

Under constitution principle I, the EBNF below is added to
`specs/001-ledger-lsp/contracts/grammar/code.bnf`, with a row in that
directory's README, in the same commit as the code that implements it. Its
`// grammar:` markers go in `src/code.rs`, and the `grammar_rules` test reads
that file as well as `src/syntax.rs`. The Helm productions are added with the
Helm code. The tables stay here: they are data for
each language, and the fixtures check them (SC-001).

## Grammar

```ebnf
/* A code file is a file of a listed type (table "File types") under a       */
/* specs/ root (research R7). Only its citation regions are read; every     */
/* other byte is masked to a space before 001's scanner runs, so line and     */
/* column positions are those of the original text.                          */
code-file        ::= (citation-region | code-text)*

citation-region  ::= comment-region | string-region

/* A node of one of the language's comment kinds, whole: line, block and    */
/* doc comments alike.                                                       */
comment-region   ::= comment-node

/* A node of one of the language's string kinds, minus its interpolations.   */
/* Delimiters are part of the region; they are never word characters, so    */
/* they don't change what the scanner finds.                                 */
string-region    ::= string-node-text (interpolation string-node-text)*

/* A node of one of the language's interpolation kinds inside a string       */
/* region. It is masked, with everything inside it (FR-003).                 */
interpolation    ::= interpolation-node

/* Helm templates (research R5): the Go-template grammar parses the file.   */
/* Its comment nodes are comment regions. YAML is parsed on its text nodes   */
/* only, and a YAML region counts only where it lies inside a text node, so  */
/* template actions are never read.                                          */
helm-template    ::= (helm-text | helm-comment | helm-action)*
helm-text        ::= yaml-text-node
helm-comment     ::= gotmpl-comment-node
helm-action      ::= gotmpl-action-node
```

`comment-node`, `string-node-text`, `interpolation-node`, `code-text`,
`yaml-text-node`, `gotmpl-comment-node` and `gotmpl-action-node` are
terminals: tree-sitter nodes of the kinds listed below, or plain text.

Code files never define entities (FR-009). Bare entity names count only in
code files inside a feature directory, against that feature's entities,
as in its Markdown (research R6).

## File types

The server chooses the language by file name. A path matches the first row
that fits.

| Type (FR-002) | Server: file names | Neovim filetypes | VS Code selector patterns |
| --- | --- | --- | --- |
| Helm chart template | `*.yaml`, `*.yml`, `*.tpl` in a `templates/` directory whose parent has `Chart.yaml` | `helm` | `**/templates/*.{yaml,yml,tpl}` (the server ignores files outside a chart) |
| Dockerfile | `Dockerfile`, `Containerfile`, `Dockerfile.*`, `*.Dockerfile`, `*.dockerfile` | `dockerfile` | `**/{Dockerfile,Containerfile,Dockerfile.*,*.Dockerfile,*.dockerfile}` |
| Gradle Kotlin DSL | `*.gradle.kts` | `kotlin` | `**/*.gradle.kts` |
| Kotlin | `*.kt`, `*.kts` | `kotlin` | `**/*.{kt,kts}` |
| Gradle Groovy | `*.gradle` | `groovy` | `**/*.gradle` |
| TypeScript | `*.ts`, `*.mts`, `*.cts` | `typescript` | `**/*.{ts,mts,cts}` |
| TSX | `*.tsx` | `typescriptreact` | `**/*.tsx` |
| JavaScript | `*.js`, `*.mjs`, `*.cjs`, `*.jsx` | `javascript`, `javascriptreact` | `**/*.{js,mjs,cjs,jsx}` |
| Java | `*.java` | `java` | `**/*.java` |
| Python | `*.py`, `*.pyi` | `python` | `**/*.{py,pyi}` |
| Lua | `*.lua` | `lua` | `**/*.lua` |
| SQL | `*.sql` | `sql` | `**/*.sql` |
| C | `*.c`, `*.h` | `c` | `**/*.{c,h}` |
| C++ | `*.cc`, `*.cpp`, `*.cxx`, `*.c++`, `*.hh`, `*.hpp`, `*.hxx` | `cpp` | `**/*.{cc,cpp,cxx,c++,hh,hpp,hxx}` |
| C# | `*.cs` | `cs` | `**/*.cs` |
| Shell | `*.sh`, `*.bash`; a file with no extension whose first line is a `sh` or `bash` shebang | `sh`, `bash` | `**/*.{sh,bash}` and language `shellscript` |
| YAML | `*.yaml`, `*.yml` | `yaml` | `**/*.{yaml,yml}` |
| JSON | `*.json` | `json`, `jsonc` | `**/*.json` |
| TOML | `*.toml` | `toml` | `**/*.toml` |
| XML | `*.xml` | `xml` | `**/*.xml` |
| Terraform | `*.tf`, `*.tfvars`, `*.hcl` | `terraform`, `terraform-vars`, `hcl` | `**/*.{tf,tfvars,hcl}` |
| Go | `*.go` | `go` | `**/*.go` |
| Rust | `*.rs` | `rust` | `**/*.rs` |

All VS Code entries are `{ scheme: 'file', pattern }`, plus the one language
entry for shell scripts that have no extension (research R11). Any file type
not in this table is not attached to and not indexed (story 4, scenario 2).

## Region kinds

Node kinds by grammar crate (versions in research R4), checked on
2026-12-22 by parsing a sample with a comment, a string, a template string
and an identifier in each language. The SC-001 fixtures pin them, so a
grammar upgrade that renames a kind fails a test.

| Language | Comment kinds | String kinds | Interpolation kinds (masked) |
| --- | --- | --- | --- |
| TypeScript, TSX, JavaScript | `comment` | `string`, `template_string` | `template_substitution` |
| Kotlin | `line_comment`, `block_comment` | `string_literal`, `multiline_string_literal` | `interpolation` |
| Java | `line_comment`, `block_comment` | `string_literal` (text blocks included) | none |
| Python | `comment` | `string` (docstrings, bytes and f-strings included) | `interpolation` |
| Lua | `comment` | `string` | none |
| SQL | `comment`, `marginalia` | `literal` | none |
| C | `comment` | `string_literal` | none |
| C++ | `comment` | `string_literal`, `raw_string_literal` | none |
| C# | `comment` | `string_literal`, `verbatim_string_literal`, `raw_string_literal`, `interpolated_string_expression` | `interpolation` |
| Shell | `comment` | `string`, `raw_string`, `ansi_c_string`, `heredoc_body` | `simple_expansion`, `expansion`, `command_substitution`, `arithmetic_expansion` |
| Dockerfile | `comment` | `double_quoted_string`, `single_quoted_string`, `json_string` | none |
| YAML | `comment` | `double_quote_scalar`, `single_quote_scalar`, `string_scalar`, `block_scalar` | none |
| Helm | Go template `comment`, and YAML's kinds on Go template `text` ranges | YAML's kinds, cut to `text` ranges | every Go template node that is not `text` |
| JSON | `comment` | `string` (keys and values) | none |
| TOML | `comment` | `string` | none |
| Gradle Groovy | `line_comment`, `block_comment` | `string_literal` | `gstring_brace_interpolation`, `gstring_dollar_interpolation` |
| XML | `Comment` | `AttValue`, `CharData`, `CDSect` | none |
| Terraform | `comment` | `quoted_template`, `heredoc_template` | `template_interpolation`, `template_directive` |
| Go | `comment` | `interpreted_string_literal`, `raw_string_literal` | none |
| Rust | `line_comment`, `block_comment` | `string_literal`, `raw_string_literal` | none |

Notes:
- **SQL** `literal` also covers numbers, which can't contain a reference.
  A double-quoted SQL identifier is an identifier, not a string.
- **YAML** `string_scalar` is the plain-scalar string, so keys and unquoted
  values count, and booleans, numbers and nulls (other scalar kinds) do not.
- **Shell**: an unquoted word, such as an argument to `echo` without quotes,
  is not a string, and neither is a `RUN` line in a Dockerfile. Only quoted
  text and heredocs count.
- **XML**: text content counts, because it is XML's string (for example
  `<description>` in a `pom.xml`).
- **Character literals** (C, C++, Java, Go, Rust, C#) can't hold a reference
  and are left out.

## Examples

| Text | References found |
| --- | --- |
| `// covers 001:FR-001` (TypeScript) | `001:FR-001` |
| ``const t = `003:FR-002 ${x.FR-001}` `` | `003:FR-002` only |
| `total = SC-001` (Python: `SC` minus `001`, outside any string) | none |
| `name: "{{ .Values.id }} 003:SC-001"` (Helm) | `003:SC-001` |
| `{{/* 003:FR-005 */}}` (Helm) | `003:FR-005` |
| `RUN make 003:FR-001` (Dockerfile) | none: a `RUN` line is code |
