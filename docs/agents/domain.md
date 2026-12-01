# Domain Docs

How the engineering skills should consume this repo's domain documentation when exploring the codebase.

## Before exploring, read these

- **`GLOSSARY.md`** at the repo root, or
- **`docs/adr/`**: read ADRs that touch the area you're about to work in, and
- **`docs/pdr/`**: read PDRs that touch the product behaviour you're about to change.

If any of these files don't exist, **proceed silently**. Don't flag their absence; don't suggest creating them upfront.
The `domain-modeling` skill (reached via `grill-with-docs` and `improve-codebase-architecture`) creates them lazily
when terms or decisions actually get resolved.

## File structure

```
/
├── GLOSSARY.md
├── docs/adr/
│   ├── 0001-card-identity-is-a-business-composite-key.md
│   └── 0002-card-images-scraped-from-gatherer.md
├── docs/pdr/
│   ├── 0001-one-active-trade-per-pair-of-players.md
│   └── 0002-search-groups-by-card-and-exposes-owner-count.md
├── backend/
└── frontend/
```

## ADR and PDR

Two kinds of decision record, each with its own folder and its own numbering:

- **ADR** (Architecture Decision Record, `docs/adr/`): a technical architecture decision. It says how something is
  built.
- **PDR** (Product Decision Record, `docs/pdr/`): a business or product decision. It says what the product does, in
  player terms, with no database, API or code.

The two kinds are independent: most ADRs answer no PDR, and most PDRs need no ADR, and no link says that one
implements the other. When a technical decision is motivated by a product decision, the ADR cites the PDR in its
context, like any other constraint. A decision that mixes a product rule and a technical mechanism is split: the rule
goes in a PDR, the mechanism in an ADR. A decision of one kind may still amend or supersede a decision of the other
kind.

Offer a record when all three hold: the decision is hard to reverse, surprising without context, and the result of a
real trade-off. Judge it on product impact for a PDR, on architecture impact for an ADR.

### Format

Both kinds use the same template: a `#` title, one or two paragraphs, then optional `## Options écartées` and
`## Conséquences`. Records are in French and terse: the decision and why, no inventory.

Frontmatter:

```
---
date: 2026-11-02
status: amends PDR-0001, ADR-0014
formerly: ADR-0021
---
```

- `date`: the day the decision was taken.
- `status`: only to link records: `amends`, `amended by`, `supersedes`, `superseded by`, followed by identifiers.
  A record without `status` is in force; never write `accepted`. `amends` and `supersedes` (and their reverse) may link
  an ADR and a PDR, in either direction.
- `formerly`: the old number of a record renumbered when ADRs and PDRs were split. Both halves of a split record carry
  the same value. It is absent from ADR-0001 to ADR-0003, which kept their number.

### Numbering

- The sequences are separate. The next number is the highest in that folder plus one.
- Write identifiers hyphenated and four-digit: `ADR-0016`, `PDR-0007`.
- An old number found in git history, a PR, an issue or a migration comment resolves through `formerly`:
  `git grep -n "formerly: ADR-0021" docs`.
- Never edit `backend/migrations/`: sqlx checks their checksums. Their old ADR numbers stay.

## Use the glossary's vocabulary

When your output names a domain concept (in an issue title, a refactor proposal, a hypothesis, a test name), use the
term as defined in `GLOSSARY.md`. Don't drift to synonyms the glossary explicitly avoids.

If the concept you need isn't in the glossary yet, that's a signal: either you're inventing language the project doesn't
use (reconsider) or there's a real gap (note it for `/domain-modeling`).

## Flag ADR and PDR conflicts

If your output contradicts an existing ADR or PDR, surface it explicitly rather than silently overriding:

> _Contradicts PDR-0001 (one active trade per pair of players), but worth reopening because…_
