# 0001 · Deterministic local selection

Accepted for the source preview. [ADR 0004](0004-sentence-queries.md) replaces the ranking revision.

The engine uses a sorted dense concept table, postings, field equality and an explicit graph. Apply bundle, lifecycle and trust filters before BM25 statistics. Match case-sensitive code paths, then apply role and trust boosts only to relevant candidates. One optional neighbor hop is independent of the sorted required closure. Retired bodies stay outside ranking. Body text remains untrusted.

A lexical-only baseline cannot answer path-only requests. The [fixed evaluation](../evaluation.md) found three of three path queries with full selection and zero with the baseline. This small corpus establishes correctness of the path signal. It does not measure productivity. The measured in-memory query cost supports deferring a persistent index and embeddings.

The ranking label is `lexical-v1`. The lexical comparison disables bonuses without changing the corpus, policy, requirement or budget rules. Keep the fixture split frozen. For a regression, revert the scoring and its fixtures together, rerun both strategies and restore the last reviewed ranking revision. Introduce a new label for a deliberate semantic change.
