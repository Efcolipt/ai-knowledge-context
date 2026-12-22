# Changelog

## 0.1.2 (Unreleased)

### Added

- An `openctx-author` Skill for creating, retiring and validating rules with `openctx check`. `openctx skill install` and `npx skills add` install it together with `openctx-workflow`. Neither Skill needs Python.
- `warnings` in `search.v1` and `impact.v1` when malformed files were excluded.

### Changed

- Ranking revision `lexical-v2`, described in [ADR 0004](https://github.com/0xFilosoF/openctx/blob/main/docs/adr/0004-sentence-queries.md). Queries ignore English function words. Plurals match their singulars. Exact names and rules for the changed paths come before text matches. An exact retired title or tag leads to the replacement.
- A packet that contains an excerpt is `partial`. Before, a cut rule could arrive with `ok`.
- Excerpts prefer sections with rare query terms over sections with many common ones.
- `--base` compares from the merge base, so commits made later on the base branch are left out.
- `openctx-workflow` reads the default Markdown packet and checks for excerpts.
- Runtime dependencies use normal SemVer ranges. `Cargo.lock` still fixes the tested versions.

### Fixed

- `impact` lists rules that depend on a changed rule through `x-openctx-requires` and reports a changed malformed rule as unresolved.
- `get` explains why a concept is unavailable and keeps the words around a URL in metadata.

## 0.1.1

- Documented the public Rust API and internal modules. Added tested examples for selecting evidence, handling request errors and inspecting the CLI.
- Moved the standalone `app`, `eval`, `index` and `skill` modules into single source files. CLI behavior, public Rust paths and v1 wire formats are unchanged.

## 0.1.0

### Added

- A Rust 2024 CLI and library for reading local OKF 0.3 workspaces.
- Deterministic lexical-v1 ranking with path, role, trust and graph signals.
- Auditable JSON and Markdown packets with mandatory dependencies, snapshot checks, byte budgets and optional offline cl100k_base metering.
- Git impact analysis, strict checks, evaluation reports, v1 schemas and an optional project workflow Skill.
- A pinned contributor comparison suite and synthetic evaluation fixtures.

### Requirements and limitations

Building the CLI requires Rust 1.94 or newer. Token budgets require the optional `tokenizer` feature. The bundled Skill has automated installation checks. Discovery and routing in individual agent clients remain untested.
