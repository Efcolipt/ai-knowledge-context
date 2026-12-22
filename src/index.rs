//! Build search and graph lookups from a parsed OKF corpus.
//!
//! Concepts are sorted by qualified ID before assigning numeric positions.
//! Those positions are local to one index and determine how score ties break.

use {
    crate::{
        domain::*,
        okf::{self, Concept},
    },
    std::collections::{BTreeMap, BTreeSet},
    unicode_normalization::UnicodeNormalization,
};

/// Apply Unicode NFKC, split on punctuation and case boundaries, then lowercase.
/// The same tokenizer processes indexed fields, queries and excerpt candidates.
pub(crate) fn words(text: &str) -> Vec<String> {
    let mut result = Vec::new();
    let mut word = String::new();
    let mut chars = text.nfkc().peekable();
    let mut lower = false;
    while let Some(c) = chars.next() {
        if !word.is_empty()
            && (!c.is_alphanumeric()
                || (c.is_uppercase() && (lower || chars.peek().is_some_and(|c| c.is_lowercase()))))
        {
            result.push(std::mem::take(&mut word));
        }
        if c.is_alphanumeric() {
            word.extend(c.to_lowercase());
        }
        lower = c.is_lowercase() || c.is_numeric();
    }
    if !word.is_empty() {
        result.push(word)
    }
    result
}

/// English function words that carry no topic. This is the default Lucene set.
/// Queries drop them. Fields keep them so document lengths stay comparable.
pub(crate) const STOP_WORDS: [&str; 33] = [
    "a", "an", "and", "are", "as", "at", "be", "but", "by", "for", "if", "in", "into", "is", "it",
    "no", "not", "of", "on", "or", "such", "that", "the", "their", "then", "there", "these",
    "they", "this", "to", "was", "will", "with",
];

/// Give an English plural and its singular the same index key.
/// A key need not be a word. For example, `cookies` and `cookie` both become `cooky`.
/// Verb forms stay distinct, so `logging` does not match a rule about logs.
pub(crate) fn fold(mut word: String) -> String {
    if word.len() > 2 && word.ends_with('s') && !word.ends_with("ss") {
        word.pop();
    }
    let ends = |endings: &[&str]| word.len() > 3 && endings.iter().any(|s| word.ends_with(s));
    if ends(&["ie"]) {
        word.truncate(word.len() - 2);
        word.push('y');
    } else if ends(&["use", "iase"]) {
        word.truncate(word.len() - 2);
    } else if ends(&["che", "she", "sse", "xe"]) {
        word.pop();
    }
    word
}

/// Lookup tables and diagnostics shared across requests on one snapshot.
pub(crate) struct Index {
    pub snapshot: String,
    pub config: Config,
    pub markdown_files: BTreeSet<String>,
    /// Concepts in qualified ID order. All numeric document references index this vector.
    pub docs: Vec<Concept>,
    pub ids: BTreeMap<String, usize>,
    pub bundles: BTreeMap<String, Value>,
    /// For each folded term, pairs of document position and term frequency.
    pub postings: BTreeMap<String, Vec<(usize, u32)>>,
    /// Normalized identifiers, titles and tags for whole-field matches.
    pub exact: BTreeMap<String, Vec<usize>>,
    /// Indexed term counts used to normalize lexical scores.
    pub lengths: Vec<usize>,
    /// Incoming concept references used to report the impact of a changed rule.
    pub reverse: Vec<Vec<usize>>,
    pub findings: Vec<Diagnostic>,
}
impl Index {
    /// Parse the snapshot, resolve local references and build the inverted index.
    /// Keep unresolved requirements as findings so the packer can reject incomplete groups.
    pub fn build(snapshot: Snapshot, config: Config) -> Result<Self> {
        let mut corpus = okf::read(&snapshot, &config.limits)?;
        corpus.docs.sort_by(|a, b| a.id.cmp(&b.id));
        let ids: BTreeMap<_, _> = corpus
            .docs
            .iter()
            .enumerate()
            .map(|(i, d)| (d.id.clone(), i))
            .collect();
        let mut postings = BTreeMap::<String, Vec<(usize, u32)>>::new();
        let mut exact = BTreeMap::<String, Vec<usize>>::new();
        let mut lengths = Vec::with_capacity(ids.len());
        let mut reverse = vec![Vec::new(); ids.len()];
        for (i, d) in corpus.docs.iter_mut().enumerate() {
            d.edges.retain(|id| ids.contains_key(id));
            for target in d.edges.iter().chain(&d.requires).collect::<BTreeSet<_>>() {
                if let Some(&j) = ids.get(target) {
                    reverse[j].push(i)
                }
            }
            if d.requires.iter().any(|id| !ids.contains_key(id)) {
                d.invalid_requires = true;
                let warning = Diagnostic::new(
                    &d.file,
                    2,
                    "INVALID_REQUIREMENT",
                    "policy",
                    "Required target is not a concept.",
                );
                corpus.findings.push(warning.clone());
                d.warnings.push(warning);
            }
            let mut fields = vec![d.id.split_once(':').map_or("", |(_, id)| id)];
            fields.extend(d.metadata["title"].as_str());
            fields.extend(
                d.metadata["tags"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str),
            );
            let mut counts = BTreeMap::<String, u32>::new();
            for field in fields {
                let tokens = words(field);
                if !tokens.is_empty() {
                    exact.entry(tokens.join(" ")).or_default().push(i)
                }
                for token in tokens {
                    *counts.entry(fold(token)).or_default() += 1;
                }
            }
            for field in [
                d.metadata["description"].as_str().unwrap_or(""),
                &d.body.visible,
            ] {
                for token in words(field) {
                    *counts.entry(fold(token)).or_default() += 1;
                }
            }
            lengths.push(counts.values().map(|&n| n as usize).sum());
            for (term, count) in counts {
                postings.entry(term).or_default().push((i, count));
            }
        }
        corpus.findings.sort_by(|a, b| {
            (&a.file, a.line, a.column, a.code).cmp(&(&b.file, b.line, b.column, b.code))
        });
        Ok(Self {
            snapshot: snapshot.id,
            config,
            markdown_files: snapshot.files.into_iter().map(|s| s.file).collect(),
            docs: corpus.docs,
            ids,
            bundles: corpus.bundles,
            postings,
            exact,
            lengths,
            reverse,
            findings: corpus.findings,
        })
    }

    /// List blocking findings without treating policy warnings as malformed input.
    pub fn errors(&self) -> impl Iterator<Item = &Diagnostic> {
        self.findings.iter().filter(|d| d.severity == "error")
    }

    /// Warn when malformed files are missing from every result on this snapshot.
    pub fn warnings(&self) -> Vec<Value> {
        if self.errors().next().is_none() {
            return Vec::new();
        }
        vec![
            json!({"code":"INCOMPLETE_SCAN","message":"Malformed files were excluded. Run openctx check."}),
        ]
    }
}

/// A distinct query term with its spelling in the task and its BM25 weight.
pub(crate) struct Term {
    pub word: String,
    pub idf: f64,
}

/// Query terms by folded key in deterministic iteration order.
pub(crate) type Terms = BTreeMap<String, Term>;

#[cfg(test)]
mod tests {
    #[test]
    fn tokenization() {
        assert_eq!(
            super::words("HTTPServer/myURL.api_name-v2+Ａ.B"),
            ["http", "server", "my", "url", "api", "name", "v2", "a", "b"]
        );
    }

    #[test]
    fn plurals_share_a_key() {
        let key = |word: &str| super::fold(word.into());
        for (one, many) in [
            ("refund", "refunds"),
            ("retry", "retries"),
            ("cookie", "cookies"),
            ("cache", "caches"),
            ("match", "matches"),
            ("address", "addresses"),
            ("index", "indexes"),
            ("status", "statuses"),
            ("alias", "aliases"),
            ("cause", "causes"),
            ("use", "uses"),
            ("cpu", "cpus"),
            ("id", "ids"),
        ] {
            assert_eq!(key(one), key(many));
        }
        for word in ["is", "us", "access", "logging", "правила"] {
            assert_eq!(key(word), word);
        }
    }
}
