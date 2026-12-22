//! Score candidates and retain the signals needed to explain each match.

use {
    super::*,
    crate::index::{STOP_WORDS, Term, Terms, fold, words},
};

/// Compare the full selection policy with the lexical baseline on the same index.
#[derive(Clone, Copy, Debug, Eq, PartialEq, clap::ValueEnum, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Strategy {
    Full,
    Lexical,
}

/// Ranking signals for one document before the packet budget is applied.
#[derive(Default, Debug)]
pub(crate) struct Hit {
    pub doc: usize,
    pub required: bool,
    lexical: f64,
    exact: bool,
    pub patterns: Vec<String>,
    role: bool,
    trust: f64,
    /// Qualified IDs of direct matches that contributed a graph boost.
    pub parents: BTreeSet<String>,
    pub terms: Vec<String>,
    pub redirects: Vec<String>,
}

/// Round scores to millionths for sorting and wire output.
pub(crate) fn micros(score: f64) -> u64 {
    (score * 1_000_000.0).round() as u64
}
impl Hit {
    /// Keep the component order aligned with the reason labels and explanation fields.
    fn weights(&self) -> [f64; 6] {
        [
            self.lexical,
            if self.exact { 1. } else { 0. },
            if self.patterns.is_empty() { 0. } else { 2. },
            if self.role { 0.5 } else { 0. },
            self.trust,
            if self.parents.is_empty() { 0. } else { 0.25 },
        ]
    }

    /// Sum the unrounded weights before converting the total to millionths.
    pub fn score(&self) -> u64 {
        micros(self.weights().iter().sum())
    }

    /// Rank mandatory documents first, then exact names and path matches, then the rest,
    /// each by total score. BM25 has no upper bound, so fixed weights alone cannot keep
    /// a rule for the changed files above unrelated text matches.
    fn priority(&self) -> (bool, bool, u64) {
        let named = self.exact || !self.patterns.is_empty();
        (self.required, named, self.score())
    }

    /// Label positive signals and include mandatory status assigned during packet fitting.
    pub fn reasons(&self, required: bool) -> Vec<&'static str> {
        let mut reasons = Vec::new();
        if required {
            reasons.push("required")
        }
        for (signal, weight) in ["lexical", "exact", "path", "role", "trust", "graph"]
            .into_iter()
            .zip(self.weights())
        {
            if weight > 0. {
                reasons.push(signal)
            }
        }
        reasons
    }

    /// Expose matched terms, path globs and individually rounded score components.
    pub fn explain(&self) -> Value {
        let [lexical, exact, path, role, trust, graph] = self.weights().map(micros);
        let mut v = json!({"terms":self.terms,"patterns":self.patterns,"lexical_micros":lexical,"exact_micros":exact,"path_micros":path,"role_micros":role,"trust_micros":trust,"graph_micros":graph});
        if !self.parents.is_empty() {
            v["parents"] = json!(self.parents)
        }
        v
    }

    /// Determine whether a document can seed expansion. Trust and role alone cannot seed it.
    fn direct(&self) -> bool {
        self.required || self.lexical > 0. || self.exact || !self.patterns.is_empty()
    }
}

/// Ordered candidates, counts of excluded matches and query terms for excerpt selection.
pub(crate) struct Ranked {
    pub hits: Vec<Hit>,
    pub gaps: BTreeMap<&'static str, usize>,
    pub terms: Terms,
}

/// Resolve required IDs and compute BM25 statistics over eligible documents.
/// Full ranking adds exact matches and contextual signals. When requested, it
/// expands one graph hop. Audit mode keeps in-scope states visible and skips expansion.
pub(crate) fn rank(
    index: &Index,
    req: &Resolved,
    strategy: Strategy,
    audit: bool,
) -> Result<Ranked> {
    req.check_scope()?;
    let full = strategy == Strategy::Full;
    let query = words(&req.task);
    let normalized = query.join(" ");
    let mut terms = Terms::new();
    for word in query {
        let key = fold(word.clone());
        // Folding turns "its" into "it", so both forms are checked.
        if ![&word, &key]
            .iter()
            .any(|w| STOP_WORDS.contains(&w.as_str()))
        {
            terms.entry(key).or_insert(Term { word, idf: 0. });
        }
    }
    let mut gaps = BTreeMap::new();
    let mut docs = Vec::with_capacity(index.docs.len());
    let mut count = 0usize;
    let mut length = 0usize;
    let mut excluded = Vec::new();
    for (i, d) in index.docs.iter().enumerate() {
        let reason = if audit && req.includes(&d.alias) {
            None
        } else {
            exclusion(d, req)
        };
        excluded.push(reason);
        let mut hit = Hit {
            doc: i,
            ..Hit::default()
        };
        if reason.is_none() {
            count += 1;
            length += index.lengths[i];
        }
        if full && req.includes(&d.alias) {
            if reason != Some("deprecated") && !req.paths.is_empty() {
                hit.patterns = d.matched(&req.paths);
            }
            hit.role = req.role.as_ref().is_some_and(|r| d.roles.contains(r));
            hit.trust = match d.trust {
                Trust::HumanReviewed => 0.2,
                Trust::MachineConfirmed => 0.1,
                Trust::Unverified => 0.,
            };
        }
        docs.push(hit)
    }
    for id in &req.required {
        let &i = index
            .ids
            .get(id)
            .ok_or_else(|| Error::required(format!("Required ID {id} is missing.")))?;
        let (target, chain) = redirect(index, i)
            .map_err(|why| Error::required(format!("Cannot resolve {id} ({why}).")))?;
        if let Some(reason) = excluded[target] {
            return Err(Error::required(format!(
                "Required concept is excluded ({reason})."
            )));
        }
        let hit = &mut docs[target];
        hit.required = true;
        for old in chain {
            if !hit.redirects.contains(&old) {
                hit.redirects.push(old);
            }
        }
    }
    if full {
        let named: BTreeSet<_> = index
            .exact
            .get(&normalized)
            .into_iter()
            .flatten()
            .chain(index.ids.get(req.task.trim()))
            .copied()
            .collect();
        for i in named {
            let (target, chain) = match excluded[i] {
                Some("out_of_scope") => continue,
                Some("deprecated") => match redirect(index, i) {
                    Ok(current) => current,
                    Err(reason) => {
                        *gaps.entry(reason).or_default() += 1;
                        continue;
                    }
                },
                _ => (i, Vec::new()),
            };
            docs[target].exact = true;
            if docs[target].redirects.is_empty() {
                docs[target].redirects = chain;
            }
        }
    }
    let avg = (length as f64 / count.max(1) as f64).max(1.);
    for (key, term) in &mut terms {
        let Some(postings) = index.postings.get(key) else {
            continue;
        };
        let df = postings
            .iter()
            .filter(|(i, _)| excluded[*i].is_none())
            .count();
        term.idf = libm::log(1. + ((count - df) as f64 + 0.5) / (df as f64 + 0.5));
        for &(i, tf) in postings {
            if matches!(excluded[i], Some("out_of_scope" | "deprecated")) {
                continue;
            }
            if excluded[i].is_none() {
                let dl = index.lengths[i] as f64;
                let tf = f64::from(tf);
                docs[i].lexical += term.idf * tf * 2.2 / (tf + 1.2 * (1. - 0.75 + 0.75 * dl / avg));
            }
            docs[i].terms.push(term.word.clone());
        }
    }
    let mut seeds = Vec::new();
    for (i, h) in docs.iter().enumerate() {
        if !h.lexical.is_finite() {
            return Err(Error::new(1, "INTERNAL", "Non-finite score."));
        }
        match excluded[i] {
            Some("out_of_scope" | "deprecated") => {}
            Some(reason) if h.direct() || !h.terms.is_empty() => {
                *gaps.entry(reason).or_default() += 1
            }
            None if h.direct() => seeds.push(i),
            _ => {}
        }
    }
    if req.expand && full && !audit {
        seeds.sort_unstable_by_key(|&i| (std::cmp::Reverse(docs[i].priority()), i));
        let mut optional = 0;
        for i in seeds {
            if !docs[i].required {
                optional += 1;
                if optional > 32 {
                    continue;
                }
            }
            for target in index.docs[i].edges.iter().take(128) {
                let Ok((j, chain)) = redirect(index, index.ids[target]) else {
                    continue;
                };
                if i == j || excluded[j].is_some() {
                    continue;
                }
                let h = &mut docs[j];
                if h.direct() || h.role {
                    h.parents.insert(index.docs[i].id.clone());
                    if h.redirects.is_empty() {
                        h.redirects = chain
                    }
                }
            }
        }
    }
    docs.retain(|h| excluded[h.doc].is_none() && (h.direct() || !h.parents.is_empty()));
    docs.sort_unstable_by_key(|h| (std::cmp::Reverse(h.priority()), h.doc));
    Ok(Ranked {
        hits: docs,
        gaps,
        terms,
    })
}
