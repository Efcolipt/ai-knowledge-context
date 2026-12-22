# openctx

Task-scoped context selection for OKF bundles in Rust

Give `openctx` a task, changed paths or mandatory rule IDs. It reads local OKF 0.3 Markdown bundles, applies trust and freshness policy, and returns cited evidence that fits a byte or token limit. A coordinator can reproduce the same knowledge snapshot in another session.

## Install

Use Rust 1.94 or newer. Check for an existing executable with `command -v openctx` on Unix or `Get-Command openctx` in PowerShell. Other projects use this name. Check the package owner and use a separate Cargo `--root` to keep installations side by side.

To install a published release from crates.io, run

```sh
cargo install openctx --locked
openctx version --format json
```

To build from a checkout, use `cargo install --path . --locked`. Append `--features tokenizer` to either install command for offline `cl100k_base` token budgets. Installation writes the Cargo executable only. Project setup and Skill installation are separate commands.

### Install the agent Skills

Two Skills teach an agent to use the CLI. `openctx-workflow` finds and applies rules. `openctx-author` writes, retires and validates them. Both work through the `openctx` executable and need no Python.

```sh
openctx skill install --target agents
```

Use `--target claude` for Claude Code. To install with Node.js instead, run `npx skills add 0xFilosoF/openctx --skill '*' --copy` in your project. See [agent selection](https://github.com/0xFilosoF/openctx/blob/main/docs/workflow.md#installing-agent-skills).

## First local run

From the repository root, try the included synthetic workspace without installing the CLI.

```sh
cargo run --locked -- -C examples/delivery pack --path src/delivery/send.rs \
  --role backend --as-of 2026-12-01T00:00:00Z --explain
```

The regular build needs neither a submodule checkout nor Python. Cargo may need the network to download dependencies. The example returns a Markdown packet. Its citation and evidence include

```text
Retry (Rule) · local:rules/retry
knowledge/rules/retry.md · lines 7–7
```

> Reuse the original event ID on every attempt.

The path matches `src/delivery/**`. The backend role adds a ranking bonus. Add the task `retry` to reproduce the [complete JSON packet](examples/delivery/packet.v1.json) with score 4,453,077. Both pack commands below return the same bytes.

```sh
./target/debug/openctx version --format json
./target/debug/openctx -C examples/delivery check --strict
./target/debug/openctx -C examples/delivery pack --task retry \
  --path src/delivery/send.rs --role backend --as-of 2026-12-01T00:00:00Z \
  --format json --explain
./target/debug/openctx -C examples/delivery pack --request request.v1.json
```

To repeat the pilot, run the held-out comparison. The full strategy must satisfy the quality gate. The report also includes the lexical baseline and per-case failures.

```sh
./target/debug/openctx -C fixtures/eval eval --cases held-out.jsonl \
  --compare --gate --format json
```

## Use your own project

Run `openctx init --dry-run` to preview changes, then `openctx init`. This creates `openctx.toml` and an empty `knowledge/` if missing. Existing Markdown is left untouched. Save a reviewed file such as [the retry rule](examples/delivery/knowledge/rules/retry.md) at `knowledge/rules/retry.md`, or point `--bundle DIR` at an existing OKF tree.

```sh
openctx check --strict
openctx search retry --explain
openctx get local:rules/retry
openctx pack --path src/delivery/send.rs --max-bytes 8192
openctx impact --path src/delivery/send.rs
```

For private task text, pass `--task-file -` and supply UTF-8 on stdin. The task is omitted from output. For machine use pass `--format json`. Successful commands write one LF-terminated result on stdout. Errors go to stderr with empty stdout. Size and timing from `--stats` go to stderr on success.

The nearest `openctx.toml` up to and including the first Git boundary sets the workspace. Its parent anchors paths. Use `--config FILE` for another workspace or `-C DIR` to change the starting directory. The [example configuration](examples/delivery/openctx.toml) shows every default. Repeat `[[bundles]]` for separate local roots with unique aliases. A missing root fails the command.

## Selection and evidence

- IDs combine the alias and the relative Markdown path without the final extension, such as `local:rules/retry`. A nonempty string `type` is enough to define a concept.
- `x-openctx-paths` adds case-sensitive workspace globs. Rules for the changed paths come before text matches. `*` stays within one component and `**` can cross directories. `x-openctx-roles` boosts relevant records. `x-openctx-owner` supplies the review contact in impact reports.
- `x-openctx-requires` lists same-bundle paths such as `["/rules/identity.md"]`. Each `--require ID` and its dependencies must appear in full. An impossible requirement fails the request.
- Defaults are 16,384 UTF-8 bytes and eight concepts. For a tokenizer build, use `--budget 2048 --tokenizer cl100k_base`. Limits cover the final serialization, including the last newline. Only complete sections or blocks can replace optional bodies.
- A packet reports `ok`, `partial` or `empty`. `partial` means that a rule was omitted or cut. Review warnings, omission counts and items with `excerpt`, and read a cut rule in full with `openctx get`. `--require-match` makes an empty lookup fail. `--allow-partial` permits recoverable format failures only. `--original` on get and `--all-statuses` on search are audit views.
- For a reproducible handoff, fix `--as-of`, pass `--expect-snapshot` and repeat shared `--require` IDs. A role is a relevance hint. `--only` limits ranking within a snapshot that still reads every configured root. Configure separate workspaces for different access rights.
- Only `--base REV` uses Git. `--head REV` defaults to HEAD. The changes since their merge base are compared with local knowledge. A shallow clone may lack that commit, so fetch the full history in CI. Record the code revision separately for non-Git requests.

## Exit codes

| Code | Meaning |
| --- | --- |
| 0 | Success, including allowed empty or partial output |
| 1 | Internal error |
| 2 | Usage, configuration, request or feature error |
| 3 | Read, containment or Git failure |
| 4 | Missing evidence, blocked requirement or insufficient budget |
| 5 | Failed check, resource ceiling or failed evaluation |
| 6 | Snapshot changed or did not match |
| 7 | Write conflict or Skill drift |

## Boundaries

Ordinary commands run locally without a service, API key, Python, Git, model or installed Skill. No analytics, fetching or document execution takes place. Trust describes supplied metadata. No computation is attested. Review source material and authorize the destination before sharing evidence. Text may contain confidential data or adversarial instructions. Consistent reads under concurrent edits are best effort. Use an immutable checkout for strict reproduction.

The 0.1 interface supports one optional graph hop, at most eight redirect hops, 32 concepts per dependency closure, and at most 64 items per packet. The Rust library is an internal integration surface. The documented CLI and v1 wire semantics are stable within the 0.1 series.

## More information

- [Rust API documentation](https://docs.rs/openctx/) or run `cargo doc --locked --no-deps --open` from a checkout
- [Command reference](https://github.com/0xFilosoF/openctx/blob/main/docs/cli.md) and [technical specification](https://github.com/0xFilosoF/openctx/blob/main/docs/technical-specification.md)
- [Agent handoffs and client status](https://github.com/0xFilosoF/openctx/blob/main/docs/workflow.md) and the [workflow](skills/openctx-workflow/SKILL.md) and [author](skills/openctx-author/SKILL.md) Skills
- [Evaluation and benchmark method](https://github.com/0xFilosoF/openctx/blob/main/docs/evaluation.md) and [JSON Schemas](schemas/v1/)
- [Pinned OKF 0.3 specification](https://github.com/open-knowledge-format/open-knowledge-format/blob/dfef2d1572aba0f9a1b7d305f6cf02836b62cce1/SPEC.md) and [compatibility manifest](compat/okf.lock.toml)
- [Contributing](https://github.com/0xFilosoF/openctx/blob/main/CONTRIBUTING.md) and [security reporting](https://github.com/0xFilosoF/openctx/blob/main/SECURITY.md)

Licensed under [Apache-2.0](LICENSE).
