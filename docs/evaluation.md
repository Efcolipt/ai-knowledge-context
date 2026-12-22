# Evaluation and performance

These measurements describe a synthetic corpus. They do not establish productivity gains or quality on a customer workspace.

## Retrieval

Run from the repository root with a locked build.

```sh
cargo build --locked
(cd fixtures/eval && sha256sum --check held-out.sha256)
./target/debug/openctx -C fixtures/eval eval --cases development.jsonl --compare --format json
./target/debug/openctx -C fixtures/eval eval --cases held-out.jsonl --compare --gate --format json
```

The corpus has 27 synthetic rules across independent ledger, stock and privacy roots. Development has 50 cases. The separate [frozen split](../fixtures/eval/held-out.jsonl) has 12 positive cases, 10 empty controls and two expected failures. Labels remain outside the roots. Keep held-out IDs and outcomes fixed during development. A changed split needs a new revision and review. The two delivery cases demonstrate the JSONL format and are too small for the gate. A [regression test](../tests/cli/operations.rs) also wraps every held-out task in a sentence and applies the same gate.

The evaluator builds one index and applies the same filters, request, explicit requirements and budgets to both strategies. The lexical strategy uses BM25 alone. The full strategy adds exact matches, code paths, role and trust bonuses and a bounded graph hop. The rank metrics use results before fitting. Coverage and exposure inspect delivered evidence. Repeated queries compare actual serialized bytes. Each result includes per-case failures and separate slices for task text, path-only and required-only requests.

### Held-out results

The fixed instant is 2026-12-01T00:00:00Z. The ranking revision is lexical-v2. The full strategy passed the gate.

| Measure | Full | Lexical |
| --- | ---: | ---: |
| Hit@3 | 12/12 | 8/12 |
| MRR@10 | 1.000 | 0.667 |
| Task-text Hit@3 | 8/8 | 7/8 |
| Path-only Hit@3 | 3/3 | 0/3 |
| Mandatory coverage | 12/12 | 7/12 |
| Forbidden exposures | 0/24 | 0/24 |
| Correct empty responses | 10/10 | 10/10 |
| Within budget | 22/22 | 22/22 |
| Byte identical | 22/22 | 22/22 |

For comparison the gate applies thresholds to the full strategy and blocks any per-case increase in missing mandatory or exposed forbidden IDs. Review other regressions by slice. Standalone strategy mode gates that strategy. A full gate needs at least ten positive and ten negative cases, nonempty denominators, Hit@3 of 85%, MRR@10 of 0.70, negative precision of 90%, complete mandatory coverage, budget integrity and repeatability, and zero forbidden exposures. Expected errors must match. See [the decision](adr/0001-selection.md) for rollback.

## Linux benchmark

```sh
python3 scripts/measure.py
```

The [Rust harness](../benches/retrieval.rs) generates 1,000 files of 4,096 bytes with five deterministic outgoing links per document. It warms the filesystem once and measures 30 new release processes and 30 calls against one prebuilt index. Each call uses the same 12-term task, instant, JSON rendering and 16,384-byte budget. Every result must equal the first packet. The median averages the middle samples and p95 uses nearest rank.

The [raw run](../benches/linux.json) used Linux x86_64, Rust 1.94.0, a Ryzen 7 5800X and NVMe SSD. The host had 64 GiB of RAM. CPU affinity selected four separate cores and the process address-space limit was 8 GiB. This approximates the target machine. A dedicated 8 GiB host and true cold-cache measurements remain untested. The run predates `lexical-v2`.

| Query | Median | p95 | Initial target |
| --- | ---: | ---: | ---: |
| New process, warm filesystem | 273.680 ms | 280.642 ms | Below 500 ms |
| Reused in-memory index | 3.331 ms | 3.417 ms | Below 50 ms |

Peak resident memory reported by Linux wait4 for the benchmark process tree was 46,340 KiB. The in-memory harness reported 45,524 KiB. The engineering target is below 256 MiB. The packet used 16,336 bytes. These measurements exclude compilation.

## Optional agent study

Keep the model, repository revision, time, permissions and acceptance tests fixed. Compare independent clean sessions using project guidance alone, guidance plus a short index and bundle access, and the same index with openctx and its workflow. Include implementation, review, planning, a client handoff, missing evidence and a mechanical change. Record first-attempt success, incorrect rule use, human correction minutes, calls, latency, cost to acceptance, failures and sample size. Use the [client trial record](workflow.md) and report untested clients. No external client study has run.
