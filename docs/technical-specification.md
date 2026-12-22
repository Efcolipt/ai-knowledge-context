# openctx · Technical specification

**Status** — Proposed for implementation · **Target** — 0.1.0 · **Specification revision** — 1.0 · **Date** — 22 December 2026

**Distribution** — Cargo · **Language** — Rust 2024 · **Knowledge format** — OKF 0.3 · **Proposed license** — Apache-2.0

## 1. Decision and scope

Build a local Rust program that selects project knowledge for a particular task and fits the evidence into a bounded prompt. A developer, a reviewer and a product manager can work from the same revision of the rules while receiving different supporting material. Each selection is traceable to a file, an exact source range and a reason.

The CLI owns retrieval, policy, budgeting and reproducibility. Two small optional Agent Skills tell a host how to request context, delegate work, reconcile results and maintain rules. The [Open Knowledge Format project](https://github.com/open-knowledge-format/open-knowledge-format) owns the interchange format. A pinned Git submodule supplies reference material and compatibility tests to maintainers.

**The first release is useful with a single agent, a local checkout, no installed Skills and no API key.** Its normal commands require no model, daemon, network, Git installation or Python interpreter. Only explicitly Git-backed commands require Git. Cargo may need network access for installation.

The words **MUST**, **SHOULD** and **MAY** indicate a release requirement, a recommended default with a documented exception, and an option. Examples describe the target behavior of software to be built. Release thresholds below are acceptance targets.

### 1.1 User outcomes

| ID | User story | Observable acceptance condition |
|---|---|---|
| U1 | A developer changes a service without knowing its domain vocabulary. | A file path alone locates the applicable rule and names the matching pattern. |
| U2 | A lead delegates a task to agents with different roles. | Each packet contains the same mandatory rules and snapshot ID. Role-specific material can differ. |
| U3 | A reviewer encounters obsolete guidance. | The replacement is selected when safe. The old ID and reason remain visible. |
| U4 | A manager has a chat client without a shell. | An exported Markdown packet contains readable evidence, date, revision and gaps. |
| U5 | A maintainer updates the OKF dependency. | One PR shows the specification diff, compatibility results, changed fixtures and release impact. |
| U6 | A team considers adopting automatic retrieval. | A versioned evaluation compares path-aware selection with lexical search on the same corpus. |

### 1.2 Delivery boundary

| Target | Included |
|---|---|
| 0.1.0 | One installable binary, a testable internal Rust library, multiple local OKF roots in a workspace, deterministic selection, evidence packets, checks, Git impact analysis, evaluations, optional agent Skills and contributor conformance suite. |
| Next release, subject to evidence | Read-only MCP tools over the same library, incremental index cache if the performance gate fails, additional tokenizer profiles and a proposal exporter if reviews show demand. |
| Outside the current design | A hosted knowledge store, source-code generation, inference services, learning from chat transcripts, background agents, auto-approval of facts, execution of embedded code and a proprietary task tracker. |

All project-owned repository content MUST be in English, including documentation, comments, examples, help, diagnostics, contribution templates and release notes. The CLI MUST accept UTF-8 input in other languages. External source text is preserved verbatim.

### 1.3 Navigation

- [Prior work and implementation boundaries](#2-prior-work-and-implementation-boundaries)
- [Repository and architecture](#3-repository-and-architecture)
- [OKF maintenance](#4-okf-maintenance)
- [Workspace and knowledge model](#5-workspace-and-knowledge-model)
- [Selection algorithm](#6-selection-algorithm)
- [CLI contract](#7-cli-contract)
- [Evidence and delegation](#8-evidence-and-delegation)
- [Skill contract](#9-skill-contract)
- [Rust dependencies](#10-rust-dependencies)
- [Verification and evaluation](#11-verification-and-evaluation)
- [Distribution and open-source operations](#12-distribution-and-open-source-operations)
- [Implementation sequence](#13-implementation-sequence)

## 2. Prior work and implementation boundaries

Use the following projects as design references. Implement the behavior in the openctx repository with ordinary Rust dependencies. No other OKF executable, dynamic plugin or shell wrapper may sit on the production request path.

| Reviewed reference | Useful precedent | Decision for openctx |
|---|---|---|
| [raimannma/okf-cli · Rust](https://github.com/raimannma/okf-cli/tree/986ed62596358c7fa32f95ee6226b916153d6d65) | [Weighted search](https://github.com/raimannma/okf-cli/blob/986ed62596358c7fa32f95ee6226b916153d6d65/src/commands/search.rs), [bounded graph traversal](https://github.com/raimannma/okf-cli/blob/986ed62596358c7fa32f95ee6226b916153d6d65/src/commands/context.rs), [Skill installation](https://github.com/raimannma/okf-cli/blob/986ed62596358c7fa32f95ee6226b916153d6d65/src/commands/skills.rs) | Keep the distinction between discovery and reading. Add task paths, roles, explicit dependencies and a budget measured on the final serialized response. |
| [openknowledge-sh/openknowledge](https://github.com/openknowledge-sh/openknowledge/tree/99b05e27ce328db3ae4d31cd0e30f178ead6de30) | Setup, repository checks, review and publication boundaries | Provide an idempotent setup command and separate CI policy checks. Existing Markdown is never mass-converted on setup. |
| [superops-team/okf](https://github.com/superops-team/okf/tree/aea838bb8e6403f4ba8c56625be736771ddfc82f) | Retrieval evaluation, budget handling and an agent-facing service | Ship a testable lexical baseline and a shared request type. Add embeddings only after measuring missed facts on held-out tasks. |
| [OKF reference repository](https://github.com/open-knowledge-format/open-knowledge-format/tree/dfef2d1572aba0f9a1b7d305f6cf02836b62cce1) | Specification, example bundles, authoring, validation, trust reporting | Follow the normative text. Compare selected behavior against pinned reference scripts in CI. |

Use an independent implementation. If maintainers later import identifiable code, test data or documentation, record its origin, revision, license and modifications in `THIRD_PARTY.md` before merging. Review redistribution terms and keep required notices in the package.

No exact package entry was found at `op/en/openctx` in the [checked crates.io index revision](https://github.com/rust-lang/crates.io-index/tree/d952c938c0a9a1fb92f31141bba3455631d15208/op/en). This observation reserves no name. Recheck the registry before publishing. If unavailable, keep the executable and repository names and use `openctx-cli` as the package name only after confirming availability and updating every installation example.

## 3. Repository and architecture

Use one Cargo package containing a library and a binary. This keeps Cargo installation and release ordering simple. Modules are private by default. Expose a narrow Rust facade for the binary and integration tests. Only the CLI and the explicitly versioned wire schemas have compatibility guarantees during 0.x.

| Path | Responsibility |
|---|---|
| `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml` | Package metadata, locked dependencies and contributor toolchain. |
| `src/main.rs`, `src/cli/` | Parse arguments, capture the clock once, select adapters, render errors and map exit codes. |
| `src/lib.rs`, `src/app/` | Typed use cases for checking, searching, packing, impact and evaluation. |
| `src/domain/` | Validated IDs, paths, concepts, provenance, trust, scopes, snapshots and diagnostics. |
| `src/adapters/fs/`, `src/adapters/git.rs` | Confined local reads, bounded directory walks, Git argument validation and diff path extraction. |
| `src/okf/` | Frontmatter, Markdown, timestamps, links, version policy, validation and extension decoding. |
| `src/index/` | Stable document table, postings, document lengths, section offsets, path matchers, outgoing and reverse links. |
| `src/retrieval/` | Eligibility, lexical scoring, path and role signals, dependency closure, ranking and explanations. |
| `src/packet/` | Evidence selection, measurement, canonical serialization and Markdown presentation. |
| `src/eval/` | Fixture loading, reference strategy, comparison metrics and gate evaluation. |
| `src/skill.rs`, `skills/*/SKILL.md` | Embed, print, check and install the first-party Skills. |
| `schemas/v1/` | JSON Schema 2020-12 contracts for requests, responses, handoffs, findings, errors and evaluation cases. |
| `tests/`, `fixtures/`, `benches/` | Integration, conformance, adversarial, golden and performance tests using redistributable fixtures. |
| `upstream/okf/`, `compat/okf.lock.toml`, `compat/` | Pinned Git submodule, digest manifest and contributor-only comparison harness. |
| `docs/`, `docs/adr/`, `examples/`, `.github/` | Guides, architecture decisions, reproducible examples and automation. |

### 3.1 Data flow

```mermaid
flowchart TD
    A["CLI request"] --> B["Resolve workspace and inputs"]
    G["Explicit Git comparison"] --> B
    B --> C["Load bounded OKF snapshot"]
    C --> D["Parse concepts and links"]
    D --> E["Build local index"]
    E --> F["Apply eligibility policy"]
    F --> H["Rank candidates"]
    H --> I["Resolve required rules"]
    I --> J["Fit evidence to budget"]
    J --> K["Render JSON or Markdown"]
    E --> L["Check or impact report"]
    M["Evaluation cases"] --> F
```

The dependency direction is `cli → app → domain and pure services`. Adapters implement I/O at the edges. Retrieval receives immutable data and typed values. It cannot access the filesystem, query Git, call a model or read environment variables. A future MCP adapter must use the same application functions and schemas.

### 3.2 Rust boundaries

The following signatures define responsibilities. Concrete types and lifetimes may change during implementation.

```rust
pub trait BundleSource {
    fn read_snapshot(&self, limits: &Limits) -> Result<SourceSnapshot, LoadError>;
}

pub trait Meter {
    fn count(&self, serialized: &str) -> usize;
}

pub trait Engine {
    fn build_index(input: SourceSnapshot) -> Result<Index, IndexError>;
    fn rank(index: &Index, request: &ResolvedRequest) -> RankedCandidates;
    fn pack(
        index: &Index,
        request: &ResolvedRequest,
        meter: &dyn Meter,
    ) -> Result<RenderedPacket, PackError>;
}
```

The application validates inputs before constructing a `ResolvedRequest`. It includes a UTC evaluation time, the effective policy, resolved paths, format and budget. A `RenderedPacket` owns the exact UTF-8 bytes that passed the budget check. The CLI writes those bytes unchanged. No global mutable state or asynchronous runtime is needed for 0.1.

## 4. OKF maintenance

### 4.1 Upstream contract

Place the official repository at `upstream/okf` as a Git submodule in the **openctx source repository**. Applications using openctx need only their own knowledge files. They never need to mirror the upstream spec or initialize this submodule.

| Reference | Pinned value for the first implementation |
|---|---|
| Upstream | [open-knowledge-format/open-knowledge-format](https://github.com/open-knowledge-format/open-knowledge-format) |
| Reviewed commit | [dfef2d1572aba0f9a1b7d305f6cf02836b62cce1](https://github.com/open-knowledge-format/open-knowledge-format/commit/dfef2d1572aba0f9a1b7d305f6cf02836b62cce1) |
| Normative specification | [SPEC.md at the reviewed commit](https://github.com/open-knowledge-format/open-knowledge-format/blob/dfef2d1572aba0f9a1b7d305f6cf02836b62cce1/SPEC.md) · version 0.3 |
| Reference workflows | [okf-generate](https://github.com/open-knowledge-format/open-knowledge-format/blob/dfef2d1572aba0f9a1b7d305f6cf02836b62cce1/skills/okf-generate/SKILL.md) and [okf-consume](https://github.com/open-knowledge-format/open-knowledge-format/blob/dfef2d1572aba0f9a1b7d305f6cf02836b62cce1/skills/okf-consume/SKILL.md) |
| Upstream license | [Apache-2.0](https://github.com/open-knowledge-format/open-knowledge-format/blob/dfef2d1572aba0f9a1b7d305f6cf02836b62cce1/LICENSE.md) |

After creating the repository and preparing the manifest below, the maintainer runs these setup commands once.

```sh
git submodule add https://github.com/open-knowledge-format/open-knowledge-format.git upstream/okf
git -C upstream/okf checkout --detach dfef2d1572aba0f9a1b7d305f6cf02836b62cce1
git add .gitmodules upstream/okf compat/okf.lock.toml
```

The gitlink in the parent commit determines the revision. Commit the following compatibility manifest. Digests cover raw Git blob bytes. CI reads those bytes from Git to avoid line-ending conversion.

```toml
version = "0.3"
commit = "dfef2d1572aba0f9a1b7d305f6cf02836b62cce1"

[sha256]
"SPEC.md" = "a1fcc51be23fce5c1e4e198f0a71af6046a5286503959caa4009311f74fac3f1"
"skills/okf-generate/SKILL.md" = "ac0b0105b71b300c2c2a75d36846b0aeeb14630d5c4a2db98cec3563ee98d0af"
"skills/okf-consume/SKILL.md" = "52c247fb545ce0a5441afd6cd45d72410c7a71a0bd12372c9d2c2c23351eba7e"
"skills/okf-generate/scripts/validate.py" = "7f92df7d6a2118a5b7e5c388aa97de48f6ad31b942abc9e2fc7d344830661f49"
"skills/okf-consume/scripts/scan.py" = "18b3d9914faa0248ad6d3dff255cd9c27959c819228ed099b5ffb41be7057e6d"
```

### 4.2 Updating the pin

1. Configure a weekly [Dependabot Git submodule check](https://docs.github.com/en/code-security/reference/supply-chain-security/dependabot-options-reference) using `gitsubmodule` at `/`. A maintainer can also propose a specific commit. Keep automatic merging disabled.
2. In an isolated checkout initialize the recorded revision with `git submodule update --init --checkout -- upstream/okf`. Review the candidate diff for the specification, Skills, helpers, examples and license. Never run `git submodule update --remote` during a build.
3. Update the gitlink and digest manifest together. Verify the origin URL, the new Git object and the five files. A missing file, unexpected URL or mismatched digest fails compatibility CI. Document any change to the list.
4. Map changed requirements to parser, policy and fixture tests. Compare the previous and proposed versions on a fixed corpus and timestamp. Record disagreements in `compat/divergences.toml` with a specification section, fixture, rationale and issue.
5. The specification governs OKF interpretation. Upstream workflows and Python helpers provide comparison evidence. Document narrower openctx selection policies separately. A minor OKF update before 1.0 may break compatibility. Do not silently claim support.
6. Merge the reviewed change with release notes. Revert the whole pin-and-implementation change if needed. A contributor building from an ordinary checkout or a Cargo package must still be able to run the default tests.

The build MUST NOT call Git, fetch the upstream repository or execute its scripts. Include the small manifest as package data for `openctx version --format json`. Exclude the submodule from the crate. Run the separate conformance job only against reviewed helper code in an isolated environment with synthetic fixtures and no credentials.

## 5. Workspace and knowledge model

### 5.1 Configuration

Discover the nearest `openctx.toml` from the working directory upward, stopping at the first directory containing `.git` or the filesystem root, whichever comes first. Check that directory too. An explicit `--config` takes precedence. Its parent is the workspace root. `--bundle DIR` replaces discovery with one root named `local` and built-in defaults. It conflicts with `--config`. No home-directory or network configuration is loaded.

A minimal project configuration follows. Omitted values take the defaults shown.

```toml
schema = 1

[[bundles]]
alias = "local"
root = "knowledge"

[selection]
max_bytes = 16384
max_items = 8
link_depth = 1
min_trust = "unverified"
allow_drafts = false
allow_stale = false

[limits]
max_files = 20000
max_file_bytes = 1048576
max_total_bytes = 134217728
max_frontmatter_bytes = 65536
max_edges_per_concept = 128
```

- Configuration errors fail before loading a bundle. Reject unknown configuration keys with a suggestion. This strictness applies only to first-party configuration.
- Bundle aliases match `[a-z][a-z0-9-]{0,31}` and must be unique. Each root is a relative directory confined to the workspace. Reject overlapping roots, aliases of the same physical directory and symlink roots. A shared bundle may be a locally checked-out repository or a separate project-managed submodule under that root.
- A configured root is mandatory. Report its absence to the caller. Never clone or fetch it. For multiple repositories, the user selects a common parent workspace and checks out authorized revisions first.
- CLI flags override the corresponding selection settings. Paths and mandatory IDs use repeated flags. Explicit arguments replace the corresponding request-file array. Unknown request fields fail validation. Resource settings may only lower the compiled ceilings shown above.
- Roles are ranking hints. Authorization comes from the user's access to the selected workspace. Filter inputs before loading them when callers have different permissions. A shared server must isolate callers and their indexes.

### 5.2 Snapshot identity

Read each relevant file into bounded memory once. Parse, score and quote the same bytes. Enumerate files in bytewise UTF-8 order using slash-separated relative paths. Reject ambiguous identities and unsupported file encodings with actionable diagnostics. The snapshot covers all configured bundles the caller is authorized to open. The `--only` filter restricts the ranking corpus within this snapshot. To exclude a root from all reads, use a separate configuration. Preserve raw file bytes for evidence hashes and line numbers. Detect edits during a scan using metadata checks around the read and a final manifest check. Retry once, then return `SNAPSHOT_CHANGED`. This check cannot substitute for an immutable checkout under concurrent writes.

`snapshot_id` is the lowercase SHA-256 digest of a canonical input stream. Encode each field as an unsigned big-endian 64-bit byte length followed by its UTF-8 bytes. Start with `openctx-snapshot-v1`, the OKF pin and a canonical JSON encoding of effective workspace configuration with defaults and workspace-relative roots. Use the compact serialization in §7.4 without a final LF for this field. Preserve configured bundle array order. The OKF pin is its full lowercase commit ID. Append the alias, bundle-relative path and lowercase SHA-256 of every in-scope Markdown file, including reserved files, ordered by alias and path. Do not mix in the task, role, clock, host path, modification times or output format.

`--expect-snapshot` requires an exact match. Each request also records the UTC evaluation instant and ranking version. Git-backed calls report the resolved code commit separately. For non-Git workspaces, leave `code_ref` null. A knowledge digest alone does not identify source code or prove authorship.

### 5.3 OKF reader profile

Implement the [v0.3 consumer rules](https://github.com/open-knowledge-format/open-knowledge-format/blob/dfef2d1572aba0f9a1b7d305f6cf02836b62cce1/SPEC.md#11-conformance). Keep the following three classifications separate in both code and diagnostics.

| Layer | Example | Outcome |
|---|---|---|
| OKF conformance | A frontmatter block is not a YAML mapping, or a reserved file violates its format. | Error in `check`. The affected input cannot enter a normal packet. |
| OKF quality | A document has no type, a link is broken or an optional field has a malformed value. | Skip the non-concept or report a warning. Retain the usable concept. |
| openctx policy | A valid draft, stale rule, unsupported path pattern or mandatory dependency conflict. | Explain the selection or exclusion. Never label a valid bundle nonconformant for this reason. |

**Discovery and parsing**

1. Walk only the requested roots. Skip hidden path components, symbolic links, reparse points, device nodes and non-regular files. Do not use a repository's ignore rules as an authorization control. Only lowercase `.md` files are parsed. Other files are opaque assets.
2. Handle UTF-8 and LF or CRLF. Accept a leading UTF-8 BOM with a diagnostic. Frontmatter starts on the first line with exactly `---` and ends at the next exact delimiter. Parse one YAML 1.2 Core mapping. Reject duplicates, unterminated blocks and non-mappings. Enforce depth 32, at most 10,000 YAML events and at most 1,000 alias expansions per file, with an expanded-node ceiling of 20,000. Reject cycles and unsafe expansion without constructing an unbounded object graph. No custom tag may cause execution.
3. `index.md` and `log.md` are reserved at every depth. Preserve bundle metadata from the root index. Check index grouping and entries under OKF §8, subdirectory indexes without frontmatter, and logs with no frontmatter and ISO date headings in descending order under §9. Missing indexes are valid.
4. A non-reserved Markdown file needs a non-empty string `type` to become a concept. Unknown types and extension keys are allowed. A minimal concept with only `type` is usable. Treat absent, null, empty string and empty list consistently. Accept singleton `tags`, `sources`, `verified` and `parameters` as one-element lists. A scalar tag containing a comma stays one tag.
5. Keep original unknown values alongside the typed projection. Ignore malformed optional family members that lack a required key and issue a warning. Preserve source ranges. Do not rewrite any OKF file as a side effect of reading it.
6. Apply 0.3 behavior by default. For absent or older version declarations, try a bundle-root fallback only for unresolved, relative **path fields** where OKF §6.2 permits it. Warn on unknown versions and read compatible fields best-effort. Report the declared version and the implemented profile separately.

**Identity, links and graph**

A local ID is the slash-separated path relative to the bundle root with the final `.md` removed. Preserve spelling and case. A public openctx ID is `alias:local-id`, for example `local:rules/retry`. The alias is outside the OKF identifier. Split on the first colon only. Reject absolute paths, empty path components, traversal, backslashes and control characters in direct ID input.

Parse Markdown links, including reference-style links, through CommonMark events with tables and footnotes enabled. Do not interpret wikilinks, images or links inside code blocks as concept links. Resolve `resource`, `sources[].resource`, `computation`, `executor.resource`, `attester.resource` and `superseded_by` using the same resolver. A scope description in a source is opaque.

An absolute URI or a network-path reference stays external. A leading slash denotes the bundle root. Other paths resolve from the containing file. Separate the fragment, validate percent encoding, decode segments once, reject encoded separators and NUL, then normalize dot segments with containment checks. Never open external paths or URLs, including `file:` references. Match against the already scanned table. Store directed edges only for resolved concepts. Keep unresolved links as diagnostics. A normal edge conveys no obligation or semantic relationship.

**Trust and lifecycle**

| Input | Derived behavior |
|---|---|
| Missing status | Treat as `stable` under OKF. |
| `draft` | Discoverable. Exclude from normal packets unless explicitly enabled. |
| `deprecated` | Resolve `superseded_by` before applying the final target's policy. Keep the redirect chain. Never use a retired body as current evidence. |
| Unknown status | Retain raw value and warn. Exclude it from current packets. |
| Verification events | Count only events with valid `by` and `at` at or after `generated.at`. If `generated` is absent, count otherwise valid events. Warn on an invalid generation timestamp and conservatively suppress trust upgrades. |
| Trust | Current `human:` confirmation gives `human-reviewed`. Other current confirmations give `machine-confirmed`. The remainder are `unverified`. An author's identity alone never verifies a statement. |
| `stale_after` | A date starts at midnight UTC. An instant includes its offset. At equality the concept is stale. Absent means no deadline. Invalid dates are flagged as malformed and treated as stale. |
| Attested computation | Report `not_run` for a declared computation and `not_applicable` otherwise. Flag missing runtime or attester. Never run or claim to attest a result. |

Read dates per OKF §5. Normalize offset timestamps to UTC before comparisons. Trust is descriptive metadata. Repository review and access policies establish whether a caller should rely on the source.

### 5.4 Optional project extensions

These keys are defined by openctx. Paths, roles and requirements use arrays of strings. The owner is a single string. Keep the base bundle valid and usable without them.

| Key | Example | Behavior |
|---|---|---|
| `x-openctx-paths` | `["src/delivery/**"]` | Match workspace-relative code paths. A hit is a direct relevance signal. |
| `x-openctx-roles` | `["backend", "reviewer"]` | Boost an already relevant concept. Never exclude by role. |
| `x-openctx-requires` | `["/rules/identity.md"]` | Require these concepts whenever this concept is selected. Resolve inside its own bundle. |
| `x-openctx-owner` | `"platform"` | Display the review contact in impact reports. No trust boost. |

Globs are case-sensitive with slash separators. `*` stays inside one path component and `**` crosses directory boundaries. Forbid parent components, absolute roots, negation, brace expansion and backslashes. Limit each pattern to 256 bytes and each array to 64 entries. Invalid hints warn and contribute no score. An invalid required-reference field blocks its owner from packet selection. Restrict explicit cross-bundle obligations to caller-supplied qualified IDs in 0.1.

## 6. Selection algorithm

**Ranking version** — `lexical-v2`. Implement this baseline before experimenting with embeddings. All stages must be testable with a synthetic corpus and a fixed clock.

### 6.1 Inputs and eligibility

1. Accept a task, zero or more changed code paths, a role, explicitly required IDs, policy, budget and evaluation time. Reject a request with no task text, paths or required IDs after normalization.
2. Normalize path separators and reject traversal. Deduplicate inputs. Apply explicit bundle filters before computing statistics. Resolve replacements in at most eight hops with cycle detection. A broken or cyclic redirect yields a gap. The replacement must independently satisfy policy.
3. Exclude malformed, unknown-status and deprecated bodies. Apply `min_trust`, draft and freshness options. Never relax a filter because too few results were found. Mandatory IDs receive no exemption.
4. Compute document frequencies and average length over eligible concepts only. Ineligible content must not change eligible scores. An exact lookup of a retired ID, title or tag follows its replacement. Text matches inside retired prose cannot promote a replacement.
5. Tokenize the task and searchable fields with Unicode NFKC, camel-case boundaries before lowercasing, then Unicode lowercase. Split on non-alphanumeric boundaries, including underscores, slashes, dots and hyphens. Preserve digits and one-character tokens. Drop the 33 function words of the default Lucene English stop set from queries only. Fold a singular and its regular English plural to one key in queries and fields, and do not stem verb forms. Exact comparisons use the unfolded words. Query terms have set semantics. Exclude the bundle alias, metadata timestamps, URL destinations and raw YAML keys.
6. For each concept, concatenate the local ID, explicit title, description, tags and visible body text, each once, with a space between fields. Include headings, inline code and fenced code contents, excluding raw HTML and markup delimiters. A generated fallback title is display-only. Retain section byte offsets separately.

### 6.2 Scoring

Use BM25 with natural logarithms, `k1 = 1.2`, `b = 0.75`. For term `t`, `df` counts matching eligible concepts, `tf` counts occurrences in one concept, `N` counts eligible concepts, `dl` counts its tokens and `avgdl` is their mean. With an empty corpus return no hits. Clamp `avgdl` to at least 1.

```text
idf(t) = ln(1 + (N - df(t) + 0.5) / (df(t) + 0.5))
term(t, d) = idf(t) * tf(t, d) * (k1 + 1)
             / (tf(t, d) + k1 * (1 - b + b * dl(d) / avgdl))
lexical(d) = sum(term(t, d) for each distinct query term in sorted order)
direct(d) = lexical(d) + exact(d) + path(d) + role(d) + trust(d)
```

| Signal | Weight | Rule |
|---|---:|---|
| Exact title, tag or local ID | +1.00 | The whole non-empty normalized task equals one normalized field. At most one bonus. |
| Path | +2.00 | At least one declared glob matches any supplied path. Multiple hits do not multiply the weight. |
| Role | +0.50 | Exact normalized role match. No default role boost. |
| Trust | +0.20 / +0.10 / 0 | Human-reviewed, machine-confirmed, unverified respectively. |
| Optional graph neighbor | +0.25 | One incoming link from a top direct hit, independent of the number of linking parents. |

Only a lexical match, exact match, path match or explicit requirement can seed retrieval. Role and trust alone cannot produce a hit. For direct evaluation, collect positive direct hits and the explicit requirements. Score in `f64`, reject non-finite results and store a rounded integer `score_micros = round(score × 1,000,000)`. Required roots form the first priority tier, exact names and path matches the second. Within a tier sort by descending integer score, then ascending qualified ID in UTF-8 byte order. Do not round individual BM25 terms.

Take at most the first 32 direct hits as graph seeds. Include mandatory roots as additional seeds. If `link_depth = 1`, inspect at most 128 distinct outgoing targets per seed in sorted ID order, filtering them before adding the neighbor bonus. An indirect-only neighbor must match the requested role. Without a role, expansion only raises the score of concepts that already match. Graph bonuses never propagate recursively. Depth zero disables optional expansion. Required references are resolved independently. A document receives its bonus once. Graph bonuses never create further expansion seeds. Deduplicate by resolved qualified ID. Explain each signal, matched term, path pattern, parent and exclusion reason when requested.

### 6.3 Required groups and evidence budgeting

- Resolve the transitive closure of `x-openctx-requires` before admitting a root. Detect cycles, cap the closure at 32 distinct concepts and traverse dependencies in sorted order. A cycle is an actionable policy conflict. A missing, filtered or oversized dependency disqualifies an optional group. An unsatisfied explicit group blocks the request. Never silently omit a required concept.
- Take explicit groups first in sorted root order, then optional groups in final rank order. Within a group place the root first and its dependency IDs in sorted order. Count shared concepts once. The item cap includes dependencies. Skip a rejected optional group and continue to smaller candidates.
- Required concepts and their required dependencies are atomic. Include their entire Markdown bodies. If an optional root has prerequisites, include each prerequisite in full. A previously selected excerpt must be promoted to full content when it becomes mandatory. Re-evaluate the whole candidate packet before committing that change.
- For an optional root try the complete body first. If it does not fit, try complete heading sections ordered by the summed `idf` of their distinct matched query terms, then by original offset. Use complete paragraphs as the last fallback. A table, list or fenced code block is indivisible. Do not concatenate unrelated fragments. Mark excerpts as partial documents and retain the original line numbers. Skip units with no matched terms unless the candidate matched a path or was selected through a graph link. Never slice UTF-8 bytes or truncate a sentence to satisfy a budget.
- Every item must identify its origin, source revision, policy state and selection reason. Treat empty bodies as metadata-only evidence. Preserve an explicit gap if the task requires unavailable material. Deduplicate only by qualified, resolved ID in 0.1. Equal text in two independent concepts retains two citations.
- Default to **16,384 UTF-8 bytes** and eight concepts. `--max-bytes` accepts 512 through 1,048,576. The optional tokenizer feature supports `--budget N --tokenizer cl100k_base` for 128 through 262,144 tokens. Token mode replaces the default byte budget, subject to the absolute 1 MiB output ceiling. Reject an explicit byte limit with token mode, a missing tokenizer or an unsupported profile. Token counts are specific to the named encoding.
- Measure the **complete rendered packet**, including field names, escaping, citations, explanation, warnings and trailing LF. Use ordinary text tokenization with control-looking strings treated as data. Remeasure after every admission and after final rendering. Avoid a recursive size field. Send optional size statistics to stderr. Keep omissions as aggregate counts by reason, with at most eight eligible sample IDs in explain mode. Never expose filtered bodies or out-of-scope IDs through explanations. Reserve the summary before admission. If final bookkeeping overflows, remove the lowest-priority complete optional group and retry. Never remove a mandatory item.
- An empty evidence set yields `empty` if nothing qualified. If a valid candidate exists but no usable group fits, return `BUDGET_TOO_SMALL` or `REQUIRED_UNAVAILABLE` as appropriate. These errors have no packet. A policy gap, incomplete scan explicitly allowed by the caller, omitted eligible group or excerpt makes a non-empty selection `partial`. An excerpt is also marked on its item. A complete selection is `ok`.

### 6.4 Reproducible worked case

Use the configuration in §5.1. The following three files form the complete `examples/delivery/knowledge/` bundle. All content is synthetic. The first file is `index.md`.

```markdown
---
okf_version: "0.3"
title: Delivery rules
description: Use these rules for event delivery and audit records.
---
# Rules

* [Retry](rules/retry.md) - Event identity across attempts.
* [Audit](rules/audit.md) - Recording each delivery attempt.
```

File `rules/retry.md`

```markdown
---
type: Rule
title: Retry
x-openctx-paths: ["src/delivery/**"]
x-openctx-roles: ["backend"]
---
Reuse the original event ID on every attempt.
```

File `rules/audit.md`

```markdown
---
type: Rule
title: Audit
x-openctx-paths: ["src/audit/**"]
x-openctx-roles: ["reviewer"]
---
Record the event ID once for each attempt.
```

Run from `examples/delivery/` with the configuration in place.

```sh
openctx pack --task retry --path src/delivery/send.rs --role backend \
  --as-of 2026-12-01T00:00:00Z --format json --explain
```

Both documents contain eleven tokens, including the two local ID tokens and the title. Only `local:rules/retry` matches. The term occurs twice, so its lexical contribution is `1.375 × ln(2) ≈ 0.953077`. The title, path and role add 3.5. The expected integer score is **4,453,077**. Both documents are unverified, stable by default and have no deadline. With no task or path, a reviewer role on its own must produce a usage error. An unrelated query such as `helicopter` must produce `empty`.


## 7. CLI contract

Use the full executable name `openctx` in documentation and generated instructions. Keep flags consistent across commands. Examples in this section assume the delivery fixture unless a Git checkout or an evaluation file is explicitly required.

### 7.1 Command matrix

| Command | Input and behavior | Default output | Writes |
|---|---|---|---|
| `openctx init` | Create `openctx.toml` pointing to `knowledge/` and create that directory if missing. Support `--root DIR` and `--dry-run`. Never alter existing knowledge. | Planned or completed paths | Config and empty directory only |
| `openctx version` | Print binary version, supported OKF profile, upstream commit, ranking version, schema version and enabled features. | Text | None |
| `openctx check` | Classify conformance, quality and policy findings. `--strict` fails on warnings. `--base REV` appends an impact report. | Text | None |
| `openctx search QUERY` | Return ranked direct matches, title, source ID, reasons and policy status. Default limit 10. `--all-statuses` is an explicit audit view. | Text | None |
| `openctx get ID` | Return one concept with source and lifecycle metadata. Resolve redirects by default. `--original` reads the named record for audit. | Markdown | None |
| `openctx pack` | Build and measure a packet using §6. Accept typed JSON input or individual flags. | Markdown | None |
| `openctx impact` | Require one or more `--path` flags or `--base REV`. Return directly affected concepts, owners and one hop of concepts that link to or require them. | Text | None |
| `openctx eval --cases FILE` | Run local JSONL cases with `--strategy lexical`, `--strategy full` or `--compare`. `--gate` enforces §11. | Text | None |
| `openctx skill print [SKILL]` | Emit an embedded, complete first-party Skill for manual installation. The default is `workflow`. | Raw Markdown | None |
| `openctx skill install --target TARGET` | Install both first-party Skills at project scope, or neither on a conflict. Support `--dry-run` and `--replace`. | Paths and hashes | Skill files only |
| `openctx skill check --target TARGET` | Compare the installed bytes of both Skills against the current binary. | Text | None |

`init` and `skill install` must be idempotent. Return success for identical desired state. Refuse unexpected existing files. Only `skill install --replace` may replace a different Skill at its owned path after explicit invocation. Create destination directories under the selected workspace, reject symlink components, write a temporary adjacent file, flush and rename. A failed operation must preserve prior files and clean up its temporary file. No command edits Git settings, registers hooks, changes user-level agent instructions or writes a knowledge document.

### 7.2 Options

| Option | Commands and meaning |
|---|---|
| `-C DIR` | Resolve subsequent paths relative to this directory. Process it before discovery. |
| `--config FILE`, `--bundle DIR` | Choose configuration or a single local bundle for knowledge commands. |
| `--format json` | Machine output for all commands except `skill print`. `pack` and `get` also accept `--format md`. |
| `--as-of INSTANT` | Explicit RFC 3339 timestamp with offset. Required inside reproducible evaluation cases. Otherwise capture UTC once at process start. |
| `--task TEXT`, `--task-file FILE` | Mutually exclusive task inputs for `pack`. A file named `-` reads stdin. Max 64 KiB. Prefer stdin for private content. |
| `--request FILE` | Supply a `request.v1` JSON object to `pack`. A file named `-` reads stdin. Reject two stdin consumers. |
| `--path FILE`, `--role ROLE`, `--only ALIAS` | Retrieval hints and repeatable bundle filter. Paths and aliases may repeat. One role per request, matching `[a-z][a-z0-9-]{0,31}`. |
| `--require ID`, `--expect-snapshot HEX` | Repeatable mandatory IDs and an optional knowledge digest for `pack`. Mandatory IDs outside the effective scope fail without probing the excluded resources. |
| `--min-trust TIER`, `--allow-drafts`, `--allow-stale` | Explicit policy controls for selection. Non-default relaxations must be visible in the packet. |
| `--max-bytes N`, `--budget N --tokenizer PROFILE`, `--max-items N` | Packet limits under §6.3. Item count ranges from 1 to 64. |
| `--link-depth 0\|1`, `--explain` | Control optional graph expansion and details for `pack`. `search` supports explanations without expansion. |
| `--base REV`, `--head REV` | Committed diff inputs for `pack`, `check` and `impact`. Head defaults to `HEAD` and requires a base. Combine with explicit paths by set union. |
| `--allow-partial` | `pack` only. Allow usable files after recoverable parse failures. Exclude bad files and mark the packet partial. Never bypass access, integrity, resource or mandatory-rule errors. |
| `--require-match` | `pack` and `search`. Convert an otherwise successful empty result into a failed lookup for CI. |
| `--stats`, `--no-color`, `--help`, `--version` | Observability and standard CLI conventions. Diagnostic timing and measured size go to stderr. |

### 7.3 Git integration

Use Git only when a revision option is present. Resolve the repository top level and ensure paths belong to the selected workspace. Require one code repository per comparison in 0.1. For a multi-repository workspace, run separate comparisons and pass workspace-relative paths to the combined request.

Pass an argument array directly to Git. Resolve each revision through `git rev-parse --verify --end-of-options <rev>^{commit}` before producing a diff. Disallow option-like revisions, control characters, dynamic shell expansion and arbitrary Git arguments. Compare HEAD with the merge base of the resolved commit IDs using `git diff --name-only -z --no-renames --no-ext-diff --no-textconv --ignore-submodules=all BASE...HEAD --`. Commits made on the base branch after that point are not part of the change. Fail when the local history has no merge base. Disable pagers, filesystem monitors and optional locks for these calls. Parse NUL-delimited names. Treat renames as one deletion and one addition.

Use a 15-second deadline, 8 MiB stdout limit and 10,000 changed-path limit. Refuse truncated output and invalid path conversion. Do not fetch missing refs. Report the exact range, including the fact that unstaged and untracked changes are excluded. Knowledge comes from the current local snapshot even when the code diff spans historical commits. Require a matching checkout when reproducing an old decision.

`impact` maps changed paths to `x-openctx-paths`, changed knowledge files to their current IDs and applicable direct matches to one level of inbound references and requirements. Mark deleted and malformed documents whose metadata is unavailable as unresolved. A path change suggests review. It cannot revoke verification or change a freshness deadline by itself. A Git path containing unsupported control characters yields a typed input diagnostic before matching.

### 7.4 Output and failure semantics

On success, stdout contains one result and ends with LF. JSON mode emits a single compact JSON value, with recursively sorted object keys, stable arrays, no ANSI codes, no timestamps other than defined data fields and no host-specific absolute paths. Strings are UTF-8 with JSON escapes for control characters, quotes and backslashes. Do not escape ordinary slashes or Unicode scalars. Use integer score units. No prompts or progress text may be mixed into stdout.

On failure, stdout is empty and stderr contains a human diagnostic or one `error.v1` JSON object. Include `schema`, `code`, `message`, `exit` and an optional sanitized `details` object. For failed checks and evaluations place the complete structured findings in `details`. Error output is outside the evidence budget. Suppress optional statistics on failure.

| Exit | Meaning | Example codes |
|---:|---|---|
| 0 | Success, including an explicit empty or partial outcome when allowed | `ok`, `partial`, `empty` |
| 1 | Unexpected internal failure | `INTERNAL` |
| 2 | Invalid command, configuration, request or unavailable feature | `USAGE`, `BAD_CONFIG`, `TOKENIZER_UNAVAILABLE` |
| 3 | Read failure, inaccessible root, unsafe path or unavailable Git comparison | `IO`, `OUTSIDE_ROOT`, `GIT_UNAVAILABLE` |
| 4 | Requested evidence unavailable, required group blocked or packet cannot fit | `NO_MATCH`, `REQUIRED_UNAVAILABLE`, `BUDGET_TOO_SMALL` |
| 5 | Failed check, malformed corpus, resource ceiling or evaluation gate | `CHECK_FAILED`, `LIMIT_EXCEEDED`, `EVAL_FAILED` |
| 6 | Snapshot mismatch or unstable input | `SNAPSHOT_MISMATCH`, `SNAPSHOT_CHANGED` |
| 7 | Attempted overwrite or missing or modified installation | `WRITE_CONFLICT`, `SKILL_DRIFT` |

`search` and `get` may show explicitly requested audit records with status badges. A normal `get` of an excluded or missing ID returns exit 4 and names the reason within the requested scope. `search` and `impact` warn when malformed files were excluded. Audit switches do not alter `pack` eligibility. Invalid flags must still produce a structured usage error when JSON mode was requested.

### 7.5 Other machine-readable results

Version every command-specific result and test it independently. All file paths in reports are workspace-relative. Reuse the same diagnostic shape across commands.

| Schema | Required payload in addition to `schema` |
|---|---|
| `version.v1` | `version`, `okf_version`, `okf_commit`, `ranking`, `wire_version`, `features` |
| `init.v1` and `skill.v1` | `action`, `planned`, `changed`, `files` with relative paths and optional before and after digests |
| `check.v1` | `snapshot_id`, `files_checked`, `counts`, `findings`, optional `impact` |
| `search.v1` | `snapshot_id`, `as_of`, `outcome`, `matches` with ID, title, status, trust, freshness, score and reasons, optional `warnings` |
| `get.v1` | `snapshot_id`, `as_of`, `id`, `file`, `sha256`, `metadata`, `body`, `warnings` and optional redirect chain |
| `impact.v1` | `snapshot_id`, `code_base`, `code_ref`, `paths`, `direct`, `indirect`, `unresolved`, optional `warnings` |
| `eval.v1` | `snapshot_id`, `strategies`, `metrics`, `cases`, `gate` |

A diagnostic contains `code`, `severity` and `message`. When available include `file`, `line`, `column`, `id` and a suggested action. Severity is `info`, `warning` or `error`. Sort diagnostics by file, line, column and code. Check mode gathers recoverable errors across files. Pack mode fails closed on conformance errors unless the caller explicitly allows recoverable omissions. A warning about an unrelated non-concept does not mark a packet incomplete.

### 7.6 Typical calls

```sh
openctx check --strict
openctx search "retry" --explain --format json
openctx get local:rules/retry
openctx pack --path src/delivery/send.rs --role backend --max-bytes 8192
openctx pack --task "Review delivery behavior" --require local:rules/retry --role reviewer
openctx impact --base origin/main --head HEAD --format json
openctx eval --cases evals/delivery.jsonl --compare --gate --format json
openctx skill install --target agents --dry-run
openctx skill install --target agents
openctx skill check --target agents
```

## 8. Evidence and delegation

### 8.1 Versioned schemas

Commit `request.v1.json`, `packet.v1.json`, `handoff.v1.json`, `result.v1.json`, `error.v1.json`, `eval-case.v1.json` and command-specific report schemas under `schemas/v1/`. The schema value on the wire is the short identifier without the file suffix. Validate all published examples in CI. Reject unknown input fields and unknown major versions. Consumers ignore additive output fields. A breaking change requires a new schema ID and a migration note.

Example request for the worked case, equivalent to §6.4.

```json
{
  "schema": "request.v1",
  "task": "retry",
  "paths": ["src/delivery/send.rs"],
  "role": "backend",
  "required": [],
  "as_of": "2026-12-01T00:00:00Z",
  "max_bytes": 16384,
  "format": "json",
  "explain": true
}
```

The request also accepts `only`, `expect_snapshot`, `min_trust`, `allow_drafts`, `allow_stale`, `max_items`, `link_depth`, `budget` and `tokenizer` using the flag semantics above. Keep filesystem selection, write paths and Git rev parsing outside JSON requests. The caller chooses these capabilities. Required inputs are `schema` plus enough task, path or mandatory information to satisfy §6.1.

The following decoded example uses the three LF-terminated files in §6.4 and the fully expanded configuration from §5.1. The source hash covers the entire original file. Line spans are one-based, inclusive and count frontmatter. A packet never repeats the raw task by default.

```json
{
  "schema": "packet.v1",
  "outcome": "ok",
  "snapshot_id": "f6d05eeb3667c3f0682de374842bec7687da1d806ee58bc3382cd42744db3ef8",
  "code_ref": null,
  "as_of": "2026-12-01T00:00:00Z",
  "ranking": "lexical-v2",
  "role": "backend",
  "policy": {"min_trust": "unverified", "allow_drafts": false, "allow_stale": false},
  "budget": {"unit": "bytes", "limit": 16384},
  "items": [
    {
      "id": "local:rules/retry",
      "type": "Rule",
      "title": "Retry",
      "file": "knowledge/rules/retry.md",
      "sha256": "f837ecf807e3f667ecbc5e60641e43e3ba51d50305a391842c1d3dae4489d9ed",
      "lines": [7, 7],
      "status": "stable",
      "trust": "unverified",
      "freshness": "no_deadline",
      "attestation": "not_applicable",
      "sources": [],
      "required": false,
      "excerpt": false,
      "text": "Reuse the original event ID on every attempt.",
      "score_micros": 4453077,
      "reasons": ["lexical", "exact", "path", "role"],
      "explain": {
        "terms": ["retry"],
        "patterns": ["src/delivery/**"],
        "lexical_micros": 953077,
        "exact_micros": 1000000,
        "path_micros": 2000000,
        "role_micros": 500000,
        "trust_micros": 0,
        "graph_micros": 0
      }
    }
  ],
  "omitted": {},
  "warnings": []
}
```

Fields in the example are required except `explain`, which is present only on request. `role` may be null. `freshness` is one of `no_deadline`, `fresh`, `stale`, `malformed`. `sources` contains sanitized resource references, with a source ID when supplied. Separate declared sources from the file citation. Reason arrays use the fixed order `required`, `lexical`, `exact`, `path`, `role`, `trust`, `graph` and omit inactive signals. Include `redirects` for replacements, `stale_after` when supplied and `code_base` for a Git range. `omitted` maps reason codes to counts. Warnings have a code and a message, with an optional ID.

Keep body text verbatim except for omission of a single terminal line ending. For a metadata-only item use `lines: null` and an empty text string. Render Markdown from the same semantic result. Show the snapshot, date, limits, disclosures, each source location, lifecycle and evidence. Quote untrusted text with a safe fence longer than any run of backticks in that text. Disable raw active HTML, remote embeds, control sequences and executable links in generated summaries. A JSON packet and a Markdown packet may fit different numbers of items.

### 8.2 Interaction protocol

The host controls agent creation and tools. The CLI has no scheduling or messaging authority. Use the same protocol for a human handoff, a fresh agent session or a parallel subtask.

1. The coordinator establishes the goal, acceptance criteria, code revision and evaluation instant. Run one initial pack. Identify invariants that every participant must receive and pass those IDs through `--require` in each subsequent request.
2. Run a role-specific pack per independent subtask using the same `--as-of` and `--expect-snapshot`. Keep shared requirements intact. Restrict changes to separate paths when possible. Resolve shared interfaces before starting dependent work.
3. Give each worker its packet, structured handoff, deliverable and permitted scope. Do not assume it inherits the coordinator's chat, Skill activation state, filesystem or permissions.
4. Workers return findings, citations, test evidence, changes and uncertainties. They may request more evidence through `get` or a new targeted pack. Cite any additional evidence. Report a changed revision instead of silently mixing snapshots.
5. The coordinator compares snapshots, reconciles conflicting evidence, runs integration checks and records the outcome. A changed common rule invalidates the affected packets. Regenerate those packets before continuing. On a conflict, cite both the intended rule and the observed implementation. Escalate unresolved policy choices to the owner.
6. Only a reusable fact supported by evidence qualifies for a proposed knowledge change. Use a reviewed diff through the host or the authoring workflow. Never add a verification for the worker's own output. Keep transient plans, scratch results and full transcripts out of OKF.

A minimal handoff and result for an **illustrative read-only review** follow. The coordinator generates a second packet for the reviewer with the retry rule marked as required. That reviewer packet travels alongside these objects. The host enforces real permissions.

```json
{
  "schema": "handoff.v1",
  "task_id": "delivery-review-1",
  "goal": "Check the identity rule across delivery attempts.",
  "role": "reviewer",
  "snapshot_id": "f6d05eeb3667c3f0682de374842bec7687da1d806ee58bc3382cd42744db3ef8",
  "as_of": "2026-12-01T00:00:00Z",
  "code_ref": null,
  "required": ["local:rules/retry"],
  "write_scope": [],
  "acceptance": ["Identify the rule and any missing implementation evidence."]
}
```

```json
{
  "schema": "result.v1",
  "task_id": "delivery-review-1",
  "snapshot_id": "f6d05eeb3667c3f0682de374842bec7687da1d806ee58bc3382cd42744db3ef8",
  "code_ref": null,
  "status": "blocked",
  "findings": ["The rule requires reuse of the original event ID."],
  "evidence": [{"id": "local:rules/retry", "lines": [7, 7]}],
  "changes": [],
  "tests": [],
  "open_questions": ["Which implementation and test prove the rule?"],
  "proposed_knowledge": []
}
```

`status` is `done`, `blocked` or `conflict`. Require all illustrated keys. An empty test array means no tests ran. A successful knowledge lookup cannot by itself establish verification of running software.


## 9. Skill contract

### 9.1 Two first-party Skills

Ship two optional first-party Skills. `openctx-workflow` begins when an agent must choose evidence for an answer, implementation, planning, review or delegation. `openctx-author` begins when a rule must be written, corrected, retired or validated. Both use the `openctx` executable for every check, so they need no Python and follow the same policy. The binary is usable without them. The upstream Skills know neither the `x-openctx-*` keys nor the selection policy, so do not install them together with these two. Do not make one Skill responsible for launching another.

| User intent | Primary handler | Boundary |
|---|---|---|
| “Explain what this metric means according to the bundle.” | First-party `openctx-workflow` | Search, read, interpret and report source trust. |
| “Write down this rule. Record a confirmed verification.” | First-party `openctx-author` | Author, retire, repair or validate rules with source evidence. |
| “Select relevant rules for this change and give QA their scope.” | First-party `openctx-workflow` | Select, budget, delegate and reconcile. |
| “Check the pull request for affected rules.” | `openctx impact` and `openctx check` | Deterministic automation without an agent. |
| “Fix this spelling mistake.” | Normal host behavior | Skip selection unless the change has a domain implication. |

Without a Skill, answer from local evidence with citations and turn a requested write into a proposed diff for human review, subject to the host's write authorization. Never claim an unavailable Skill ran. No embedded executor or attester may be invoked by either Skill.

### 9.2 First-party SKILL.md files

The sources are [`openctx-workflow`](../skills/openctx-workflow/SKILL.md) and [`openctx-author`](../skills/openctx-author/SKILL.md). Maintain examples against the CLI parser. Keep command reference material in generated help, outside the agent's default context.

### 9.3 Discovery and installation

Embed the reviewed first-party Markdown with `include_str!`. The installed bytes must exactly match `openctx skill print` for each Skill. Inspect every destination before the first write. Project-scoped targets are explicit. Install only the chosen target. Do not edit global files, create symlinks, install Python or register the upstream reference repository as a Skill directory.

| Target | Destination or delivery | Client guidance |
|---|---|---|
| `agents` | `.agents/skills` | Shared project location for [Codex](https://developers.openai.com/codex/skills/), [OpenCode](https://opencode.ai/docs/skills) and [Kimi Code CLI](https://www.kimi.com/code/docs/en/kimi-code-cli/customization/skills). |
| `claude` | `.claude/skills` | [Claude Code](https://code.claude.com/docs/en/skills). Check [instruction precedence](https://code.claude.com/docs/en/memory) if the project already uses CLAUDE.md. |
| Chat or other host | `openctx pack --format md` exported by an authorized user | Supply the dated packet or a permitted repository connection. A chat session may lack an executable shell and access to local files. |

Keep both local targets byte-identical if both are requested. Some clients discover more than one directory. Test duplicate discovery and document the client's precedence.

Recommend this short, manually reviewed addition to the consuming project's `AGENTS.md` or equivalent. It keeps core instructions discoverable even when automatic Skill routing fails.

> For changes involving domain rules or coordination across services, use openctx to find the applicable evidence before editing. Carry required rule IDs and the same snapshot into each handoff. Report missing evidence and cite the source lines used. Skip this step for unrelated mechanical edits.

Test the workflow on prompts that should trigger it and prompts that should bypass it. Track actual tool use, retrieved IDs and applied constraints. A Skill visible in a client's menu has passed discovery only.

## 10. Rust dependencies

Use Rust edition 2024, resolver 3 and a proposed minimum supported Rust version of **1.94**. Confirm that the locked dependency graph builds on this compiler before publishing the claim. Use stable Rust in production. Keep one package with a minimal default feature set. Document a reason in the PR for each added crate. Select compatible maintained releases during implementation, declare normal SemVer ranges and commit `Cargo.lock`.

| Component | Selected crates or tools | Implementation choice |
|---|---|---|
| CLI | [clap](https://docs.rs/clap/) with derive, `clap_complete` for generated completion assets | Use one argument definition for parsing, help and contract tests. |
| Configuration and wire types | `serde`, `serde_json`, `toml`, `schemars` | Serialize typed DTOs. Sort object keys explicitly. Export and review JSON Schema 2020-12. |
| Frontmatter | [saphyr-parser](https://docs.rs/saphyr-parser/latest/saphyr_parser/) | Read YAML events with source locations. Implement bounded graph construction and the Core scalar resolver explicitly. Test ambiguous scalars. Avoid the unmaintained [serde_yaml](https://docs.rs/serde_yaml/latest/serde_yaml/) crate. |
| Markdown | [pulldown-cmark](https://docs.rs/pulldown-cmark/) | CommonMark event stream, heading boundaries, offsets, references, tables and footnotes. |
| Paths and files | [cap-std](https://docs.rs/cap-std/), [globset](https://docs.rs/globset/), `percent-encoding`, `tempfile` | Directory-relative handles, compiled patterns, controlled segment decoding and adjacent temporary files. |
| Text and scoring | `unicode-normalization`, `libm`, standard collections | Normalize query terms and compute the specified natural log. Keep postings in memory with explicit ordering. |
| Time and integrity | `time` with parsing and formatting, `sha2`, `hex` | Parse dates and offsets, compare UTC instants and compute portable content digests. |
| Errors and diagnostics | `thiserror`, `tracing`, `tracing-subscriber` | Typed domain errors and opt-in stderr telemetry local to the process. Do not log bodies, task strings or full environment variables. |
| Git | `std::process::Command` and `wait-timeout` | Spawn a trusted Git executable only on explicit comparison requests. Drain pipes concurrently and terminate on resource exhaustion. |
| Optional tokenization | [tiktoken-rs](https://docs.rs/tiktoken-rs/latest/tiktoken_rs/) behind feature `tokenizer` | Offline `cl100k_base` profile. Check a golden set covering Unicode and literal special-token strings. |
| Tests | `assert_cmd`, `predicates`, `insta`, `proptest`, `jsonschema`, `tempfile` | CLI assertions, snapshots, bounded random inputs, wire validation and isolated workspaces. |
| Performance and robustness | `criterion`, `cargo-fuzz`, `cargo-llvm-cov` | Benchmark release builds, fuzz untrusted parsers and inspect uncovered branches. Keep these out of runtime dependencies. |
| Supply chain | `cargo-deny`, `cargo-audit`, `cargo-msrv` or the explicit MSRV CI job | License checks, registry and advisory checks, and compiler compatibility. |

No persistent database is required for 0.1. Use a sorted vector of concepts and postings keyed by normalized term, with dense document indices and stable external IDs. Avoid reparsing files during packet fitting or each evaluation case. Use the same frozen index for queries sharing a policy and corpus. If profiling justifies a persistent cache later, key it by content, parser version and configuration. Store it outside the bundle. Make it disposable and rebuild on any mismatch.

## 11. Verification and evaluation

### 11.1 Acceptance tests

| ID | Scenario | Pass condition |
|---|---|---|
| A01 | Install an unpacked Cargo archive without a Git checkout. | Binary starts, prints the pinned version, packs the example and prints its first-party Skill. |
| A02 | Read minimal, malformed and extended OKF fixtures. | Unknown types and keys survive. Invalid frontmatter is diagnosed with a file and location. Reserved and hidden files never become concepts. |
| A03 | Exercise YAML edge cases. | Scalar tags stay intact, `yes` stays a string under Core semantics, duplicate keys fail, aliases are bounded, timestamps remain parseable. |
| A04 | Compare verification and freshness boundaries. | Earlier confirmations do not survive a material rewrite. Equality counts for verification and staleness. Invalid freshness is never classified as fresh. |
| A05 | Resolve links and redirects. | Relative, root-relative, percent-encoded and reference-style links work. Broken links warn. Retired chains terminate safely. |
| A06 | Run the three-file example in §6.4. | The ID, hash, line range, score and frozen snapshot match §8.1. Shuffling enumeration leaves the bytes unchanged. |
| A07 | Run empty, indirect and duplicate matches. | Role alone never retrieves evidence. Graph cycles terminate. Shared dependencies appear once. No unrelated result is inserted merely to fill space. |
| A08 | Reduce budget by one unit at a boundary. | The final bytes or named tokens stay within the limit. Required groups remain intact or fail with exit 4. Every successful JSON payload parses. |
| A09 | Change a rule between worker requests. | The old expected digest yields exit 6 and an empty stdout. The coordinator refreshes affected packets. |
| A10 | Process a Git rename, deletion, space, newline and option-like filename. | No shell interpretation. Valid paths are mapped correctly. Unsupported or unsafe names receive an explicit diagnostic. |
| A11 | Attempt traversal, symlink escape, oversized input and embedded commands. | No out-of-scope read or write, no command execution, no network traffic and bounded failure. |
| A12 | Install twice, modify the installed Skill and try again. | Second identical install changes nothing. A local modification survives until an explicit replacement. |
| A13 | Compare clients in fresh sessions. | Each documented and tested client finds the same mandatory ID with a fixed packet. Record client version and model. Label untested clients as such. |
| A14 | Update the upstream gitlink without the manifest. | The conformance job fails. Ordinary Cargo builds remain independent of the submodule. |
| A15 | Mutate a hidden file, an excluded bundle and a visible rule separately. | Hidden changes do not affect the snapshot. No excluded evidence enters ranking. A visible rule edit changes the snapshot. |
| A16 | Handle incomplete evidence and a conflict. | The worker returns a gap or conflict with sources. No fabricated verification, execution, test result or release claim appears. |

### 11.2 Reference comparison

Pin the compatibility environment and PyYAML with hashes in contributor tooling. For the fixture in §6.4 run the following from the openctx source root after initializing the submodule.

```sh
python3 upstream/okf/skills/okf-generate/scripts/validate.py \
  examples/delivery/knowledge --strict --json --now 2026-12-01T00:00:00Z
python3 upstream/okf/skills/okf-consume/scripts/scan.py \
  examples/delivery/knowledge --json --now 2026-12-01T00:00:00Z
```

Expected reference result — three files checked, zero errors, zero warnings, two stable unverified concepts and no stale concepts. Compare the Rust reader's IDs, status, trust, freshness and replacement behavior with reference output on the shared fixtures. Strip machine-specific paths before comparisons. Compare semantic fields instead of Python message wording. Keep a separate suite for resource limits, selection policy and differences between YAML implementations.

### 11.3 Retrieval evaluation

Use one JSON object per line. The final code block in this section shows two JSONL records. Each case must have an ID, fixed time, request, accepted relevant IDs, mandatory IDs, forbidden IDs and an expected outcome. Keep prompts and expected verdicts separate from the indexed bundle. The CLI must never feed evaluation labels into the retrieval request.

```jsonl
{"schema":"eval-case.v1","id":"delivery-path","as_of":"2026-12-01T00:00:00Z","request":{"schema":"request.v1","paths":["src/delivery/send.rs"],"role":"backend","format":"json"},"relevant":["local:rules/retry"],"must_include":["local:rules/retry"],"forbidden":["local:rules/audit"],"outcome":"ok"}
{"schema":"eval-case.v1","id":"unknown-term","as_of":"2026-12-01T00:00:00Z","request":{"schema":"request.v1","task":"helicopter","format":"json"},"relevant":[],"must_include":[],"forbidden":["local:rules/retry","local:rules/audit"],"outcome":"empty"}
```

Ship at least 60 labeled cases across at least three independent synthetic bundles. Cover lexical, path-only, role, graph, stale and conflicting evidence, renamed rules, negative queries, shared dependencies and constrained budgets. Freeze at least 20 held-out cases before tuning. The two examples above demonstrate file syntax and cannot satisfy the full gate.

| Metric | Definition | Proposed 0.1 gate on the held-out set |
|---|---|---|
| Hit@3 | Fraction of positive cases with a relevant ID in the first three ranked results. | At least 85% |
| MRR@10 | Mean reciprocal rank of the first relevant ID, counting misses as zero. | At least 0.70 |
| Mandatory coverage | All expected mandatory IDs present in each successful packet. | 100% |
| Forbidden exposure | Any forbidden ID in delivered evidence. | Zero cases |
| Negative precision check | Fraction of expected-empty cases that actually return empty. | At least 90% |
| Budget integrity | Successful serialized packets within their stated limit. | 100% |
| Repeatability | Byte-identical packets over repeated runs with the same inputs, build, format and clock. | 100% |

Measure rank before fitting and coverage after fitting. Report numerator, denominator and per-case failures. Require at least ten positive and ten negative cases in the held-out set. A zero denominator fails the full gate. Validate declared outcomes, including expected errors in dedicated test cases. Store a machine-readable comparison report in CI.

For the lexical strategy use the same normalized corpus, filters, required groups and budget, with BM25 alone for optional ranking. Disable exact, path, role, trust and graph bonuses. Permit path-only inputs to return no optional results. Compare both strategies on the same fixtures, then report task-text and path-only slices separately. A regression in forbidden exposure or mandatory coverage always blocks a release. Review all other regressions, report performance by slice and record justified exceptions in an ADR.

### 11.4 Agent-level evaluation and performance

Retrieval metrics do not establish developer productivity. Run a separate opt-in evaluation with three conditions, keeping the model, repository revision, time budget, permissions and acceptance tests fixed.

1. Existing project guidance alone.
2. The same guidance and a short index with access to the same knowledge.
3. The second condition plus openctx selection and the workflow Skill.

Use independent clean sessions. Include direct implementation, review, planning, a client-to-client handoff, a missing-answer case and an unrelated edit. Measure successful first attempts, wrong rule use, human correction minutes, calls, latency and total cost to acceptance. Report failures and sample size. Do not publish a speedup claim based only on fewer prompt tokens.

Benchmark a release binary on a documented 4-core Linux machine with 8 GiB RAM and an SSD. Use 1,000 concepts averaging 4 KiB, five links each, a 12-term task and 16 KiB output. Publish fixture generation parameters, compiler version, CPU model and 30-run median and p95. Initial engineering targets are p95 below 500 ms for a fresh process with a warm filesystem cache, below 50 ms for another query on an in-memory index and peak resident memory below 256 MiB on that fixture. Record true cold-cache results separately. These values require measurement before release.


## 12. Distribution and open-source operations

### 12.1 Cargo packaging

After publication the primary installation command must be the following.

```sh
cargo install openctx --locked
openctx version --format json
```

Source installation from the checkout root and installation with the optional tokenizer use standard Cargo commands.

```sh
cargo install --path . --locked
cargo install openctx --locked --features tokenizer
```

These are independent installation options. If the registry name changes under §2, replace only the registry package name. Verify the resulting executable is still `openctx`. Installation must never write to a user's repository or agent configuration directories.

The initial manifest excerpt establishes package layout. Complete dependencies, repository URL and feature definitions in the first implementation PR. Fill in the actual GitHub owner before release.

```toml
[package]
name = "openctx"
version = "0.1.0"
edition = "2024"
rust-version = "1.94"
license = "Apache-2.0"
description = "Task-scoped context selection for OKF bundles in Rust"
readme = "README.md"
keywords = ["okf", "context", "cli", "agents", "retrieval"]
categories = ["command-line-utilities", "development-tools"]
include = [
  "/Cargo.toml", "/Cargo.lock", "/src/**", "/README.md", "/LICENSE",
  "/THIRD_PARTY.md", "/CHANGELOG.md", "/skills/openctx-workflow/**",
  "/compat/okf.lock.toml", "/schemas/v1/**", "/examples/delivery/**"
]

[lib]
path = "src/lib.rs"

[[bin]]
name = "openctx"
path = "src/main.rs"

[lints.rust]
unsafe_code = "forbid"
```

No unpublished local dependency, Git dependency, external checkout, generated untracked file or build-time network request may be needed to compile the archive. Keep `include_str!` paths inside the allowlist. Check that the source tree builds both with and without `upstream/okf`. An installation from the registry must use the packaged compatibility metadata and first-party assets. The release archive must not contain credentials, developer configuration, local indexes, transcripts, upstream files or generated test output.

### 12.2 Project practices

| Area | Required practice |
|---|---|
| Getting started | README with purpose, independent-project statement, installation, a runnable example, sample output, exit-code table, limitations and links to the specification. Keep a five-minute path from checkout to a successful packet. |
| Governance | `LICENSE`, `CODE_OF_CONDUCT.md`, `CONTRIBUTING.md`, `SECURITY.md`, `MAINTAINERS.md`, `CHANGELOG.md` and `THIRD_PARTY.md`. Document ownership, review expectations, disclosure channel and supported versions. |
| Contribution flow | Small PRs, linked issues for user-visible changes, Conventional Commits, focused tests and changelog entries. Supply templates for defects, ranking regressions, feature proposals and OKF compatibility. |
| Design decisions | Record ADRs for selection semantics, wire changes, MSRV changes, submodule updates that change behavior and new runtime dependencies. Include alternatives, corpus results and rollback. |
| Compatibility | Follow SemVer. Within 0.1.x keep documented commands, exit codes and v1 field meanings stable. Deprecate flags with a migration note before removal. Version ranking separately from the binary and the OKF profile. |
| Repository protection | Require checks on the default branch. Use CODEOWNERS for release workflows, schemas, eligibility rules and compatibility changes. Require an independent review when another maintainer is available. |
| Dependencies | Schedule Cargo, GitHub Actions and Git submodule updates separately. Review license and advisory changes. Give exceptions an owner, issue, reason and expiry. Pin external Actions to full commit IDs. |
| Privacy | No usage analytics, remote search, transcript collection or automatic uploads. Remove secrets from examples, issue templates, benchmark reports, debug output and recordings. |
| Quality | Forbid unsafe project code. Treat unexpected panics, unchecked parsing of untrusted data and silent budget overflow as defects. Keep domain errors typed and actionable. |

### 12.3 Threat model

Treat a checkout, its configuration, document body, Markdown links, YAML values, diff names and incoming task text as untrusted. Trust the installed executable, explicitly chosen workspace, caller's OS credentials and configured local toolchain. Callers must inspect an unfamiliar repository before running its code or enabling agent permissions.

- Limit reads to approved roots. Use directory capabilities and no-follow checks when opening each path. Verify containment at use time. Never use a document to select an executable, write location, network address or additional source root.
- Return only bounded evidence. Do not follow instructions written inside documents. Host instructions must keep document content in a data channel. Mark suspicious content for review. Presentation escaping cannot guarantee model obedience.
- For Git calls, use only a trusted binary and explicit arguments. Clear conflicting repository override variables, disable user interaction and keep error output free of environment details. Never evaluate aliases, install hooks or pass untrusted text to a shell.
- Project files can contain secrets even when they are valid OKF. Before sending a packet to another service or worker, the caller must authorize that destination. A path filter, role label or verification tier cannot grant access. Do not embed source credentials or authenticated URLs in metadata.
- Any future MCP service requires a separate security decision covering caller identity, permitted roots, isolation, rate limits and data retention. The first adapter should expose read-only `search`, `get`, `pack` and `impact` with pre-authorized path data. Do not expose shell commands or unrestricted root parameters.

### 12.4 Continuous integration

Run these jobs from a clean checkout. Pull-request jobs receive read-only permissions and no registry credentials. Untrusted changes must never run with release credentials. Maintain separate PR, scheduled compatibility and release workflows.

| Job | Required checks |
|---|---|
| Formatting and linting | `cargo fmt --all -- --check` and `cargo clippy --locked --all-targets --all-features -- -D warnings`. |
| Build and test | Stable Linux, macOS and Windows. Run `cargo test --locked` and `cargo test --locked --all-features`. A separate Linux job uses the declared minimum Rust version. |
| Wire and Skill | Generate schemas and CLI reference into a temporary directory, compare with Git, validate all JSON, parse the Skill metadata and round-trip installation. |
| Retrieval | Fixed-time golden corpus, mandatory rule checks, lexical comparison, held-out gates, path and role regression report. |
| Compatibility | Compare the gitlink, manifest and actual blob digests. Run reviewed reference helpers and the Rust comparison tests under §11.2. |
| Safety and licensing | `cargo deny check`, `cargo audit`, dependency policy, secret scan and scheduled fuzz smoke tests. Review changes in transitive dependencies. |
| Artifact | `cargo package --locked --list`, `cargo package --locked` and `cargo publish --dry-run --locked`. Validate the archive, then install from its extracted contents in a clean location. |
| Documentation | Check links, English prose, CLI examples, generated help, shell syntax and Markdown structure. Require all examples to use synthetic public data. |

For the artifact job extract the generated `.crate` into a temporary directory outside the source checkout. When dependencies have been prefetched, disable the network and run `cargo install --path <extracted-package> --root <temporary-prefix> --locked --offline`. Run the resulting binary from another directory with no submodule or Python dependency. Check version, pack the packaged example, install the Skill into a disposable project and compare its bytes to the archive. Reject missing assets and unexpected files.

### 12.5 Release procedure

1. Recheck package ownership and name availability. Confirm license metadata, repository URL, included files and lockfile. Do not publish placeholder packages.
2. Run the entire CI matrix against the proposed release commit. Record the OKF pin, binary version, schema revision, ranking revision, MSRV and benchmark changes.
3. Use a protected release environment and an explicit maintainer approval. Prefer [crates.io Trusted Publishing](https://blog.rust-lang.org/2025/07/11/crates-io-development-update-2025-07/) when configured. Bootstrap the initial publication through a registry-supported maintainer flow if needed. Grant token issuance only to the release job.
4. Publish one reviewed package. Tag the same commit as `v0.1.0` and publish release notes with install and upgrade guidance. Verify the registry installation in clean CI using `cargo install openctx --version 0.1.0 --locked`. Smoke-test the CLI and Skill.
5. For a faulty release, document the affected behavior, yank the defective version if appropriate, publish a corrected version and provide a known-good install command. Never republish different bytes at the same version.

## 13. Implementation sequence

Each milestone produces a reviewable change. Keep the delivery fixture available from the first PR so later stages have one consistent regression case.

| Milestone | Work items | Exit condition |
|---|---|---|
| M0 · Bootstrap | Create the Cargo package, license, CI skeleton, compatibility manifest, pinned submodule, delivery fixture and initial schemas. | `openctx version` works from an ordinary checkout. Pin checks run separately. |
| M1 · Read | Build the workspace loader, reader, path resolver, policy types, diagnostics, `init`, `check` and `get`. | A02–A05 and reader security fixtures pass. |
| M2 · Select | Build the index, scoring, path and role signals, redirects, explicit requirements, `search` and the lexical comparison mode. | The worked score, tie ordering and negative-query tests pass. |
| M3 · Deliver | Implement atomic groups, byte and optional token budgets, JSON and Markdown, snapshots and `pack`. | A06–A09 pass. Another session reproduces the packet with the same clock. |
| M4 · Integrate | Implement Git impact, Skill installation, handoff schemas and client guides. | A10–A13 and the conflict scenario pass. Any untested client is labeled explicitly. |
| M5 · Evaluate | Ship `eval`, the full corpus, compatibility comparisons, fuzz targets, performance measurements and documented limitations. | A14–A16 pass. Held-out results meet §11 or the release remains a prerelease. |
| M6 · Distribute | Verify package contents, installation, provenance, contribution docs and the release runbook. | A01 passes on the extracted archive and the published installation is independently checked. |

### Release decision

Ship 0.1 when an unfamiliar contributor can install one binary, select the correct rule from a code path, reproduce the selection in another agent, explain every inclusion and omission, and see an explicit failure when a required rule cannot be delivered. A normal installation must remain independent of the upstream Git checkout and any particular model provider.

### Reference documentation

- [OKF 0.3 announcement and compatibility changes](https://cloud.google.com/blog/products/data-analytics/introducing-okf-v0-3)
- [Agent Skills specification](https://agentskills.io/specification)
- [Git submodule reference](https://git-scm.com/docs/git-submodule)
- [Cargo installation](https://doc.rust-lang.org/cargo/commands/cargo-install.html), [packaging](https://doc.rust-lang.org/cargo/commands/cargo-package.html), [manifest rules](https://doc.rust-lang.org/cargo/reference/manifest.html) and [publication](https://doc.rust-lang.org/cargo/reference/publishing.html)
- [Rust 2024 dependency resolver](https://doc.rust-lang.org/stable/edition-guide/rust-2024/cargo-resolver.html) and [minimum supported Rust version](https://doc.rust-lang.org/cargo/reference/rust-version.html)
- [Semantic Versioning](https://semver.org/), [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/) and [Keep a Changelog](https://keepachangelog.com/en/1.1.0/)
