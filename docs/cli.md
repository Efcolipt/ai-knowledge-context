# Command reference

Generated from the Rust argument definitions.

## `openctx`

```text
Task-scoped context selection for OKF bundles in Rust

Usage: openctx [OPTIONS] <COMMAND>

Commands:
  init     Create a workspace config and an empty knowledge directory
  version  Show binary, ranking, OKF pin and wire versions
  check    Report conformance, quality and policy findings
  search   Discover direct matches without graph expansion
  get      Read one qualified ID, following replacements by default
  pack     Select task evidence and fit the entire response to a budget
  impact   Map changed files to affected rules and their inbound links
  eval     Measure retrieval and delivery on fixed JSONL cases
  skill    Manage the optional project-scoped agent Skills

Options:
  -C <DIR>
          Resolve file arguments and discovery from DIR

      --config <FILE>
          Read a specific workspace configuration

      --bundle <DIR>
          Use a single local OKF root with default settings

      --format <FORMAT>
          Emit JSON, or Markdown for pack and get

          [possible values: md, json]

      --as-of <INSTANT>
          Freeze evaluation time at an RFC 3339 instant

      --stats
          Print elapsed time and measured output size to stderr

      --no-color
          Disable terminal colors

  -h, --help
          Print help

  -V, --version
          Print version
```

## `openctx init`

```text
Create a workspace config and an empty knowledge directory

Usage: openctx init [OPTIONS]

Options:
  -C <DIR>
          Resolve file arguments and discovery from DIR

      --root <DIR>
          [default: knowledge]

      --config <FILE>
          Read a specific workspace configuration

      --dry-run


      --bundle <DIR>
          Use a single local OKF root with default settings

      --format <FORMAT>
          Emit JSON, or Markdown for pack and get

          [possible values: md, json]

      --as-of <INSTANT>
          Freeze evaluation time at an RFC 3339 instant

      --stats
          Print elapsed time and measured output size to stderr

      --no-color
          Disable terminal colors

  -h, --help
          Print help
```

## `openctx version`

```text
Show binary, ranking, OKF pin and wire versions

Usage: openctx version [OPTIONS]

Options:
  -C <DIR>
          Resolve file arguments and discovery from DIR

      --config <FILE>
          Read a specific workspace configuration

      --bundle <DIR>
          Use a single local OKF root with default settings

      --format <FORMAT>
          Emit JSON, or Markdown for pack and get

          [possible values: md, json]

      --as-of <INSTANT>
          Freeze evaluation time at an RFC 3339 instant

      --stats
          Print elapsed time and measured output size to stderr

      --no-color
          Disable terminal colors

  -h, --help
          Print help
```

## `openctx check`

```text
Report conformance, quality and policy findings

Usage: openctx check [OPTIONS]

Options:
  -C <DIR>
          Resolve file arguments and discovery from DIR

      --strict
          Fail on warnings as well as errors

      --base <REV>
          Add paths changed since the merge base with this local revision

      --config <FILE>
          Read a specific workspace configuration

      --bundle <DIR>
          Use a single local OKF root with default settings

      --head <REV>
          End revision, defaulting to HEAD

      --format <FORMAT>
          Emit JSON, or Markdown for pack and get

          [possible values: md, json]

      --as-of <INSTANT>
          Freeze evaluation time at an RFC 3339 instant

      --stats
          Print elapsed time and measured output size to stderr

      --no-color
          Disable terminal colors

  -h, --help
          Print help
```

## `openctx search`

```text
Discover direct matches without graph expansion

Usage: openctx search [OPTIONS] <QUERY>

Arguments:
  <QUERY>


Options:
  -C <DIR>
          Resolve file arguments and discovery from DIR

      --limit <LIMIT>
          [default: 10]

      --all-statuses
          Include retired and filtered records in this audit view

      --config <FILE>
          Read a specific workspace configuration

      --bundle <DIR>
          Use a single local OKF root with default settings

      --only <ALIAS>
          Restrict selection to this bundle alias. Repeatable

      --format <FORMAT>
          Emit JSON, or Markdown for pack and get

          [possible values: md, json]

      --min-trust <MIN_TRUST>
          [possible values: unverified, machine-confirmed, human-reviewed]

      --allow-drafts


      --as-of <INSTANT>
          Freeze evaluation time at an RFC 3339 instant

      --allow-stale


      --stats
          Print elapsed time and measured output size to stderr

      --no-color
          Disable terminal colors

      --path <FILE>
          Workspace-relative changed file. Repeatable

      --role <ROLE>
          Boost relevant concepts for this role

      --explain
          Include scoring signals and matched patterns

      --require-match
          Fail when no concepts match

  -h, --help
          Print help
```

## `openctx get`

```text
Read one qualified ID, following replacements by default

Usage: openctx get [OPTIONS] <ID>

Arguments:
  <ID>


Options:
  -C <DIR>
          Resolve file arguments and discovery from DIR

      --original
          Read the original record for audit

      --config <FILE>
          Read a specific workspace configuration

      --only <ALIAS>
          Restrict selection to this bundle alias. Repeatable

      --bundle <DIR>
          Use a single local OKF root with default settings

      --min-trust <MIN_TRUST>
          [possible values: unverified, machine-confirmed, human-reviewed]

      --allow-drafts


      --format <FORMAT>
          Emit JSON, or Markdown for pack and get

          [possible values: md, json]

      --allow-stale


      --as-of <INSTANT>
          Freeze evaluation time at an RFC 3339 instant

      --stats
          Print elapsed time and measured output size to stderr

      --no-color
          Disable terminal colors

  -h, --help
          Print help
```

## `openctx pack`

```text
Select task evidence and fit the entire response to a budget

Usage: openctx pack [OPTIONS]

Options:
  -C <DIR>
          Resolve file arguments and discovery from DIR

      --request <FILE>
          Supply a request.v1 object. Use - for stdin

      --config <FILE>
          Read a specific workspace configuration

      --task <TEXT>


      --bundle <DIR>
          Use a single local OKF root with default settings

      --task-file <FILE>
          Read up to 64 KiB of UTF-8 task text. Use - for stdin

      --format <FORMAT>
          Emit JSON, or Markdown for pack and get

          [possible values: md, json]

      --require <ID>
          Require a qualified ID and all of its prerequisites. Repeatable

      --as-of <INSTANT>
          Freeze evaluation time at an RFC 3339 instant

      --expect-snapshot <HEX>


      --max-bytes <MAX_BYTES>
          Maximum serialized bytes (512..1048576)

      --stats
          Print elapsed time and measured output size to stderr

      --budget <BUDGET>
          Token limit (128..262144). Requires the tokenizer feature

      --no-color
          Disable terminal colors

      --tokenizer <PROFILE>


      --max-items <MAX_ITEMS>


      --link-depth <LINK_DEPTH>
          Use links from matching concepts, 0 or 1. A linked concept that matches nothing else is added only when it declares the requested role

      --allow-partial
          Skip recoverable conformance errors and mark the packet partial

      --only <ALIAS>
          Restrict selection to this bundle alias. Repeatable

      --min-trust <MIN_TRUST>
          [possible values: unverified, machine-confirmed, human-reviewed]

      --allow-drafts


      --allow-stale


      --path <FILE>
          Workspace-relative changed file. Repeatable

      --role <ROLE>
          Boost relevant concepts for this role

      --explain
          Include scoring signals and matched patterns

      --require-match
          Fail when no concepts match

      --base <REV>
          Add paths changed since the merge base with this local revision

      --head <REV>
          End revision, defaulting to HEAD

  -h, --help
          Print help
```

## `openctx impact`

```text
Map changed files to affected rules and their inbound links

Usage: openctx impact [OPTIONS]

Options:
  -C <DIR>
          Resolve file arguments and discovery from DIR

      --path <FILE>


      --base <REV>
          Add paths changed since the merge base with this local revision

      --config <FILE>
          Read a specific workspace configuration

      --bundle <DIR>
          Use a single local OKF root with default settings

      --head <REV>
          End revision, defaulting to HEAD

      --format <FORMAT>
          Emit JSON, or Markdown for pack and get

          [possible values: md, json]

      --as-of <INSTANT>
          Freeze evaluation time at an RFC 3339 instant

      --stats
          Print elapsed time and measured output size to stderr

      --no-color
          Disable terminal colors

  -h, --help
          Print help
```

## `openctx eval`

```text
Measure retrieval and delivery on fixed JSONL cases

Usage: openctx eval [OPTIONS] --cases <FILE>

Options:
  -C <DIR>
          Resolve file arguments and discovery from DIR

      --cases <FILE>


      --config <FILE>
          Read a specific workspace configuration

      --strategy <STRATEGY>
          [possible values: full, lexical]

      --bundle <DIR>
          Use a single local OKF root with default settings

      --compare


      --format <FORMAT>
          Emit JSON, or Markdown for pack and get

          [possible values: md, json]

      --gate


      --as-of <INSTANT>
          Freeze evaluation time at an RFC 3339 instant

      --stats
          Print elapsed time and measured output size to stderr

      --no-color
          Disable terminal colors

  -h, --help
          Print help
```

## `openctx skill`

```text
Manage the optional project-scoped agent Skills

Usage: openctx skill [OPTIONS] <COMMAND>

Commands:
  print    Print the embedded Markdown exactly
  install  Install all Skills in the chosen project directory
  check    Compare installed bytes with this build

Options:
  -C <DIR>
          Resolve file arguments and discovery from DIR

      --config <FILE>
          Read a specific workspace configuration

      --bundle <DIR>
          Use a single local OKF root with default settings

      --format <FORMAT>
          Emit JSON, or Markdown for pack and get

          [possible values: md, json]

      --as-of <INSTANT>
          Freeze evaluation time at an RFC 3339 instant

      --stats
          Print elapsed time and measured output size to stderr

      --no-color
          Disable terminal colors

  -h, --help
          Print help
```

## `openctx skill print`

```text
Print the embedded Markdown exactly

Usage: openctx skill print [OPTIONS] [SKILL]

Arguments:
  [SKILL]
          Skill to print

          Possible values:
          - workflow: Read project rules for a task
          - author:   Write, retire and validate project rules

          [default: workflow]

Options:
  -C <DIR>
          Resolve file arguments and discovery from DIR

      --config <FILE>
          Read a specific workspace configuration

      --bundle <DIR>
          Use a single local OKF root with default settings

      --format <FORMAT>
          Emit JSON, or Markdown for pack and get

          [possible values: md, json]

      --as-of <INSTANT>
          Freeze evaluation time at an RFC 3339 instant

      --stats
          Print elapsed time and measured output size to stderr

      --no-color
          Disable terminal colors

  -h, --help
          Print help (see a summary with '-h')
```

## `openctx skill install`

```text
Install all Skills in the chosen project directory

Usage: openctx skill install [OPTIONS] --target <TARGET>

Options:
  -C <DIR>
          Resolve file arguments and discovery from DIR

      --target <TARGET>
          [possible values: agents, claude]

      --config <FILE>
          Read a specific workspace configuration

      --dry-run


      --bundle <DIR>
          Use a single local OKF root with default settings

      --replace
          Replace modified installations at the owned paths

      --format <FORMAT>
          Emit JSON, or Markdown for pack and get

          [possible values: md, json]

      --as-of <INSTANT>
          Freeze evaluation time at an RFC 3339 instant

      --stats
          Print elapsed time and measured output size to stderr

      --no-color
          Disable terminal colors

  -h, --help
          Print help
```

## `openctx skill check`

```text
Compare installed bytes with this build

Usage: openctx skill check [OPTIONS] --target <TARGET>

Options:
  -C <DIR>
          Resolve file arguments and discovery from DIR

      --target <TARGET>
          [possible values: agents, claude]

      --config <FILE>
          Read a specific workspace configuration

      --bundle <DIR>
          Use a single local OKF root with default settings

      --format <FORMAT>
          Emit JSON, or Markdown for pack and get

          [possible values: md, json]

      --as-of <INSTANT>
          Freeze evaluation time at an RFC 3339 instant

      --stats
          Print elapsed time and measured output size to stderr

      --no-color
          Disable terminal colors

  -h, --help
          Print help
```
