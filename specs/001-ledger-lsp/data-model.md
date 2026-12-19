# Data Model: Ledger LSP

## Entity: Root

A directory named `specs`. Features see only features in the same root.

## Entity: Feature

| Field | Type | Notes |
| --- | --- | --- |
| dir | path | `specs/NNN-slug` |
| name | string | `NNN-slug`, matched exactly by a qualified namespace |
| number | u64 | leading digits, matched by a numeric namespace |
| title | string? | from `# Feature Specification: ...` |
| defs | map Key → [Definition] | rebuilt when a file in the feature changes |

## Entity: Key

| Field | Type | Notes |
| --- | --- | --- |
| kind | FR, NFR, SC, Story, Task, Check, Entity | |
| name | string | normalized: numbers without leading zeros, suffix lower-case |

## Entity: Definition

| Field | Type | Notes |
| --- | --- | --- |
| key | Key | |
| file, range | location | the id token |
| text | string | the rest of the defining line |
| tentative | bool | data-model headings that count only if `spec.md` lists the name |

## Entity: Reference

| Field | Type | Notes |
| --- | --- | --- |
| key | Key | |
| namespace | (string, range)? | present on qualified references |
| range | range | the whole token |
| role | Plain or Parent | Parent for a task's story markers |

## Resolution

A reference resolves to exactly one of:

| Outcome | Diagnostic | Severity |
| --- | --- | --- |
| Resolved (one or more definitions in distinct files, for entities) | none | |
| Undefined | `undefined` (FR-007) | warning |
| UndefinedParent (namespace, or Parent role with no story) | `undefined-parent` (FR-008) | error |
| AmbiguousNamespace | `ambiguous` (FR-009) | error |
| AmbiguousDefinition | `ambiguous` (FR-009) | warning |
