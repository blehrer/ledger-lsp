# Quickstart: Validating Reference Completion

Every scenario runs through a `mise` task. The fixture workspace is
`tests/fixtures/specs`: 001-photo-albums, 002-sharing, and 003-import-a and
003-import-b, which share a number, plus a README at the top of `specs/`.

## 1. Server, over stdio

```sh
mise run test:server
```

`tests/lsp.rs` gains completion tests that check:

| Scenario | Request | Expect |
| --- | --- | --- |
| Bottom up (story 1) | An id typed in 002-sharing's spec, where 001-photo-albums also defines it | 002's item first and inserting the bare id, then 001's inserting the `001:` form |
| Shared number | An id defined by 003-import-a | Inserts `003-import-a:` and the id |
| Top of root | Any id, in `specs/README.md` | Every item is qualified |
| Top down (story 2) | The namespace `001` and `:`, then `001` and `:` followed by `FR-` | All of 001's entities, then only its requirements |
| Namespace prefix | The digits `00` | One `Module` item per feature, inserting the shortest unique namespace and `:` |
| Story marker (story 3) | Inside `[` of a task line in 001's tasks.md | Only 001's stories |
| Prose | Each word of a sentence | Empty lists |
| Mid-reference | Cursor inside an existing qualified reference | `textEdit.range` covers the whole reference |

Each test then resolves every returned `newText` with `textDocument/definition`
at the inserted position and checks that it lands on the item's definition
(FR-006).

`mise run check` must still pass with 001's tests unchanged (SC-005).

## 2. Corpus

```sh
mise run fetch:corpus && mise run test:corpus
```

- **Round trip (SC-001)**: for each pinned repository, one document per
  feature plus each top-level document. For every entity in the root, the test
  requests completion on its full id and on its namespace form, inserts each
  item, and resolves it. Expect 100% agreement.
- **Prose (SC-003)**: lines with no reference. The test requests completion at
  the end of every word and counts non-empty answers. Expect at most 1%. If
  this fails, the namespace floor in research R2 is the value to change.

## 3. Editors

```sh
mise run test:vscode
mise run test:nvim --container   # every version in editors/nvim/test/versions.txt
```

Each e2e test types the start of an id and of a namespace, accepts the first
item, and asserts the inserted text (SC-004). The Neovim test uses the
plugin's default config, without extra setup (story 3, scenario 3).

## 4. Latency

```sh
mise run bench
```

The table gains a `completion` row per repository. Expect p95 under 10 ms on
the largest repository (SC-002).
