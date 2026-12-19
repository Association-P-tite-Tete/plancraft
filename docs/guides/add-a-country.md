# Add a country

*Version française : [ajouter-un-pays.md](ajouter-un-pays.md).*

This guide is for people who want to bring the rules of their country (or region) to PlanCraft,
without knowing its code. A country is added as a **rule pack**: a folder of JSON files under
`data/rules/`. The format is described in [`data/rules/README.md`](../../data/rules/README.md) and
checked by the schemas `data/rules/pack.schema.json` and `data/rules/schema.json`.

## 1. Before you start

- Open an issue with the **"New country"** template (*Issues* > *New issue*): say which country,
  which domains (areas, stairs, safety…) and which official texts.
- Jurisdiction code: ISO 3166-1 alpha-2 for a country (`BE`, `CH`), ISO 3166-2 for a region
  (`BE-BRU`, `CH-VD`, `CA-QC`). A region names its country as `parent` and inherits its rules.
- A complete example is waiting for you: the pack of the fictitious country `XX` in
  [`data/rules/xx/`](../../data/rules/xx/) (made-up values; the application never loads it).

## 2. Copy the template

1. Copy [`data/rules/_template/`](../../data/rules/_template/) to `data/rules/<lowercase code>/`,
   for example `data/rules/be/`.
2. In `pack.json`: replace `XY` with your code, set the `version` (`0.1.0` to start), the
   `published_on` date, the `languages` (the country's language first; English is welcome), the list
   of `domains` and the country profile `defaults` (document language, `locale`, paper, currency,
   VAT profile, graphic conventions).
3. One `<domain>.json` file per declared domain, no more, no less.

## 3. Write a rule

- `id`: `<country>.<domain>.<name>` in lowercase (`be.stairs.riser_height`), with `country` and
  `domain` matching the id.
- `summary`: one **rephrased** sentence per pack language. Never copy the text of a standard.
- `nature`: `regulation` (mandatory, the default) or `practice` (good practice).
- `versions`: one entry per version of the text, with `valid_from` (included) and `valid_until`
  (excluded, absent while in force), the `parameters` (value and unit: `mm`, `m2`, `deg`…) and the
  `source`.
- `check` (optional): automatic check of an object property (`min` or `max` of a door's clear
  width, for example; see `data/rules/xx/safety.json`).
- `cases`: at least one test case. A case gives a date and the expected values; for a rule with a
  check, a measure and the expected finding. Cases run at every load and in CI.

## 4. Sourcing checklist

For every version of every rule, the `source` must let anyone find the text again:

- [ ] **Text**: official name of the text (act, decree, code, standard) in `source.text`.
- [ ] **Version**: version or publication date of the text in `source.version`, article in
  `source.article`.
- [ ] **Date**: date you read it in `source.consulted_on` (YYYY-MM-DD); if you read it somewhere
  other than the official site, where in `source.consulted_via`.
- [ ] **Link**: address of the official publication in `source.url`.
- [ ] **Status**: `unverified` when entered; `verified` only after a review against the official
  text.
- [ ] **Reviewer**: the person who reviewed it, in `verified_by`, with `verified_on`. Not the
  person who entered the rule.

## 5. Clean-room rules

PlanCraft is free, independent software ([CONTRIBUTING.md](../../CONTRIBUTING.md)):

- **Rephrase**: every summary is written in your own words; a figure (a height, a width) can be
  reused, a sentence cannot be copied.
- **No paid standard copied**: a paid standard is cited by its reference (number, year, article);
  no excerpt, table or figure.
- **No traced symbol**: a country's graphic symbols are drawn by the project from public
  descriptions, never copied from a standard, a guide or a piece of software.
- No data or text taken from proprietary software, its libraries or its internal documentation.

## 6. Check

- `cargo test -p plancraft-rules`: schemas, declared files, test cases.
- Without recompiling: `plancraft-cli run --command rules.packs.load '{"path": "data/rules/be"}'`
  loads your pack, runs its cases and gives the number of rules loaded; an assistant (MCP) can
  chain `rules.packs.load` then `rules.list {"country": "BE"}`.
- A rejected pack returns `invalid_pack` with the file and the JSON path of the error.

## 7. Deliver

- For the application to embed your pack, add each of its files to `BUILTIN_FILES` in
  `crates/plancraft-rules/src/lib.rs` (CI checks that nothing is missing), or ask for it in the
  issue.
- Open a pull request that closes the issue, with the clean-room box ticked and your sources under
  "Sources publiques".
