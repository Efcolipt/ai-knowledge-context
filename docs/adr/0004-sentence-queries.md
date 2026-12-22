# 0004 · Sentence queries and visible cuts

Accepted for 0.1.2.

An agent describes a task in a sentence and usually knows the changed files. The held-out cases use one or two words. With `lexical-v1`, wrapping the same tasks as "Add a test for …" returned evidence for every empty control, because words such as "a" and "for" matched unrelated rules. A plural did not find its singular. A path bonus of 2.0 lost to several matching words, since BM25 has no upper bound. A rule cut to one section still arrived with `ok`.

`lexical-v2` changes selection as follows.

- Queries drop the 33 English function words of the default Lucene stop set. Fields keep them, so document lengths and the scores of other words stay the same.
- Queries and fields fold a singular and its regular English plural to one key. Titles, tags and IDs still need the exact words for the exact-match bonus.
- Exact names and path matches form a priority tier between mandatory concepts and text matches. The bonuses stay in the score.
- An exact retired title or tag leads to the replacement, as an exact retired ID already did. Retired prose still promotes nothing.
- Excerpt sections are ordered by the summed `idf` of their distinct query terms instead of their number.
- A packet with an excerpt is `partial`. The `excerpt` field and all other v1 fields keep their meaning.

A linked concept without its own match still needs the requested role. Adding every neighbor would put unrelated rules into packets and break the held-out case `shared-ledger`. The help text now states this limit.

## Alternatives

| Alternative | Reason to reject |
| --- | --- |
| Snowball stemming | It folds `logging` and `logs`, which exposes a forbidden rule in the held-out case `phrase-tag` and adds a dependency |
| A longer stop list with pronouns and modal verbs | It gave the same corpus results as the shorter published list |
| A minimum score | A threshold depends on corpus size and hides correct matches in small bundles |
| A larger path bonus | Any constant loses to a longer query |

## Corpus results

The held-out file and its digest are unchanged and pass the gate. A regression test wraps the same tasks in two sentences and applies the same gate. Five development cases cover a sentence, a sentence without a topic, a plural, a retired title and a path that competes with text. The delivery golden keeps its score of 4,453,077.

To roll back, revert the scoring, its fixtures and the ranking label together.
