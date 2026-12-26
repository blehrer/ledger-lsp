# Data Model: Related Places

Nothing is stored. These are the shapes one request builds and drops.

## Place

An item, by 005's data model, that shares something with the start and does not cite it.

| Field | Meaning |
| --- | --- |
| `item` | the entity or section that holds the line |
| `line` | its best line, with the text |
| `to` | the entity it relates to: the start, or for a feature the best match inside it |
| `score` | the rank's basis; never shown, because it means nothing alone |
| `reasons` | one or more, strongest first |

Rules: a place never cites `to`, and never lies in the start's own text or
feature (for a feature). It has a shared file, or at least two different words or numbers.

## Reason

`File(name)`, `Word(text)` or `Number(text)`. Words are given as the line
writes them. At most five are shown.

## Prompt

Text made of the start's own text, its citing items, its places and the fixed
questions, in that order. Counts say what was left out.

## Expired item

| Field | Meaning |
| --- | --- |
| `item` | a requirement, success criterion, user story or data-model entity |
| `name` | what it names that is called gone |
| `said` | the later line that says so, with its feature |

Rules: `said` is in a later feature, by number or timestamp. A task or a
checklist item is never an expired item, but may be `said`.
