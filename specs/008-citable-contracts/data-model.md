# Data Model: Citable Contracts

## Contract

| Field | Meaning |
| --- | --- |
| path | its identity: the file's real place |
| feature | the feature whose folder holds it, or none at the top of the repository |

Rules (FR-001, research R3): one of the folders above it is `contracts`, and
that folder is inside a feature or beside a `specs/` root. Ignored files are
not contracts. Only the path is stored.

It appears and disappears with its file. Moving a file makes a new contract:
nothing remembers the old name.

## Contract path

| Field | Meaning |
| --- | --- |
| text | the path as written, without a section or closing full stops |
| range | the path, or the whole link |
| place | Markdown text, link, comment or string |

It resolves to one of these (FR-003, research R4):

| Result | When |
| --- | --- |
| one contract | the first place that has the file |
| several, ambiguous | only by the search in every feature |
| another file | a file is there, but it is no contract: plain text |
| missing | no file is there, it is in Markdown, and it has an extension |
| nothing | anything else: plain text |

## Item: Contract

A node of 005's walk, beside Entity, Feature, Section and Code file.

| Kind | Identity | Goes on? |
| --- | --- | --- |
| Contract | path | yes, both ways |

It takes the place of Section and Code file inside a contract. An entity that
the contract defines is still an Entity.
