//! Fit ranked concepts and their dependencies into a serialized evidence packet.
//!
//! [`admit`] tries complete groups before excerpting optional bodies. [`Fitter::fit`]
//! measures the final representation so citations and omission reports count too.

pub(crate) mod render;
use {
    crate::{
        domain::*,
        index::{Index, Terms, fold, words},
        retrieval::{Hit, Ranked, closure, micros},
    },
    std::{
        collections::{BTreeMap, BTreeSet},
        ops::Range,
    },
};

/// A complete serialized packet and the measurements used by the CLI and evaluation.
pub(crate) struct Rendered {
    pub bytes: String,
    /// Length in the request's budget unit, which may differ from the UTF-8 byte count.
    pub size: usize,
    pub outcome: &'static str,
    pub ids: Vec<String>,
}

/// Count UTF-8 bytes or ordinary `cl100k_base` tokens in the serialized output.
pub(crate) fn measure(budget: Budget, output: &str) -> usize {
    #[cfg(feature = "tokenizer")]
    if budget.tokenizer.is_some() {
        return tiktoken_rs::cl100k_base_singleton()
            .encode_ordinary(output)
            .len();
    }
    let _ = budget;
    output.len()
}

/// An admitted document with an optional byte range into its original Markdown body.
#[derive(Clone)]
struct Pick {
    doc: usize,
    required: bool,
    redirects: Vec<String>,
    excerpt: Option<Range<usize>>,
}

/// A tentative packet. Cloning the state lets an entire evidence group succeed or fail together.
#[derive(Default, Clone)]
struct State {
    picks: Vec<Pick>,
    omitted: BTreeMap<&'static str, usize>,
    samples: Vec<(usize, &'static str)>,
}
impl State {
    /// Count all omissions but retain only a bounded sample for explanations.
    fn omit(&mut self, doc: usize, why: &'static str) {
        *self.omitted.entry(why).or_default() += 1;
        if self.samples.len() < 8 {
            self.samples.push((doc, why))
        }
    }

    /// Merge duplicate picks. Upgrading an excerpt to mandatory evidence restores its full body.
    fn add(&mut self, doc: usize, required: bool, redirects: Vec<String>) {
        if let Some(pick) = self.picks.iter_mut().find(|p| p.doc == doc) {
            if required {
                pick.required = true;
                pick.excerpt = None;
            }
            if pick.redirects.is_empty() {
                pick.redirects = redirects
            }
        } else {
            self.picks.push(Pick {
                doc,
                required,
                redirects,
                excerpt: None,
            })
        }
    }
}

/// Shared context for rendering different candidate selections against the same budget.
struct Fitter<'a> {
    index: &'a Index,
    req: &'a Resolved,
    hits: BTreeMap<usize, &'a Hit>,
    /// Snapshot warnings. Any of them makes the packet partial.
    scan: Vec<Value>,
}
impl Fitter<'_> {
    /// Convert a body byte range to a citation with inclusive source line numbers.
    fn item(&self, pick: &Pick) -> Value {
        let d = &self.index.docs[pick.doc];
        let empty = Hit::default();
        let h = self.hits.get(&pick.doc).copied().unwrap_or(&empty);
        let body = &d.body;
        let range = pick.excerpt.clone().unwrap_or(0..body.text.len());
        let text = &body.text[range.clone()];
        let breaks = |s: &str| s.as_bytes().iter().filter(|&&b| b == b'\n').count();
        let start = body.line + breaks(&body.text[..range.start]);
        let lines = (!text.is_empty()).then(|| [start, start + breaks(text)]);
        let mut item = json!({"id":d.id,"type":d.kind,"title":d.title,"file":d.file,"sha256":d.hash,"lines":lines,
            "status":d.status,"trust":d.trust,"freshness":d.freshness(self.req.as_of),"attestation":d.attestation,"sources":d.sources,
            "required":pick.required,"excerpt":pick.excerpt.is_some(),"text":text,"score_micros":h.score(),"reasons":h.reasons(pick.required)});
        if self.req.explain {
            item["explain"] = h.explain()
        }
        if d.deadline.is_some() {
            item["stale_after"] = d.metadata["stale_after"].clone()
        }
        if !pick.redirects.is_empty() {
            item["redirects"] = json!(pick.redirects)
        }
        item
    }

    /// Serialize a trial selection, dropping optional omission samples before rejecting it.
    /// Token budgets still enforce the absolute byte ceiling.
    fn fit(&self, state: &State) -> Option<Rendered> {
        let req = self.req;
        let ceiling = if req.budget.tokenizer.is_some() {
            MAX_BYTES
        } else {
            req.budget.limit
        };
        let min_bytes: usize = state
            .picks
            .iter()
            .map(|p| {
                p.excerpt
                    .as_ref()
                    .map_or_else(|| self.index.docs[p.doc].body.text.len(), Range::len)
            })
            .sum();
        if min_bytes > ceiling {
            return None;
        }
        let mut warnings = self.scan.clone();
        let mut items = Vec::new();
        let mut ids = Vec::new();
        for pick in &state.picks {
            let d = &self.index.docs[pick.doc];
            items.push(self.item(pick));
            ids.push(d.id.clone());
            warnings.extend(d.warnings.iter().map(|w| w.warning(&d.id)));
        }
        let cut = state.picks.iter().any(|p| p.excerpt.is_some());
        let outcome = if !self.scan.is_empty() {
            "partial"
        } else if items.is_empty() {
            "empty"
        } else if state.omitted.is_empty() && !cut {
            "ok"
        } else {
            "partial"
        };
        let mut packet = json!({"schema":"packet.v1","outcome":outcome,"snapshot_id":self.index.snapshot,
            "code_ref":req.comparison.as_ref().map(|r|&r.head),"as_of":utc(req.as_of),"ranking":RANKING,
            "role":req.role,"policy":req.policy,"budget":req.budget,"items":items,"omitted":state.omitted,"warnings":warnings});
        if let Some(c) = &req.comparison {
            packet["code_base"] = json!(c.base);
            packet["code_scope"] = json!(
                "Committed changes only. Unstaged and untracked changes are excluded. Knowledge is local."
            );
        }
        let mut samples = if req.explain { state.samples.len() } else { 0 };
        loop {
            if samples > 0 {
                packet["omitted_samples"] = Value::Array(
                    state
                        .samples
                        .iter()
                        .take(samples)
                        .map(|(i, reason)| json!({"id":self.index.docs[*i].id,"reason":reason}))
                        .collect(),
                )
            } else {
                packet.as_object_mut()?.remove("omitted_samples");
            }
            let bytes = match req.format {
                Format::Json => json_line(&packet),
                Format::Md => render::markdown(&packet),
            };
            if bytes.len() <= ceiling {
                let size = measure(req.budget, &bytes);
                if size <= req.budget.limit {
                    return Some(Rendered {
                        bytes,
                        size,
                        outcome,
                        ids,
                    });
                }
            }
            samples = samples.checked_sub(1)?;
        }
    }

    /// Try whole sections before blocks, ordering each group by the total weight of
    /// its distinct query terms and then by source offset.
    fn excerpts(&self, h: &Hit, terms: &Terms) -> Vec<Range<usize>> {
        let body = &self.index.docs[h.doc].body;
        let indirect = !h.patterns.is_empty() || !h.parents.is_empty();
        let mut choices = Vec::new();
        for units in [&body.sections, &body.blocks] {
            let mut ranked = Vec::new();
            for unit in units {
                if unit.raw.is_empty() || unit.raw.len() == body.text.len() {
                    continue;
                }
                let score = if terms.is_empty() {
                    0
                } else {
                    let found: BTreeSet<_> = words(&body.visible[unit.visible.clone()])
                        .into_iter()
                        .map(fold)
                        .collect();
                    micros(
                        found
                            .iter()
                            .filter_map(|key| terms.get(key))
                            .map(|t| t.idf)
                            .sum(),
                    )
                };
                if score > 0 || indirect {
                    ranked.push((std::cmp::Reverse(score), unit.raw.start, unit.raw.end))
                }
            }
            ranked.sort_unstable();
            choices.extend(ranked.into_iter().map(|(_, a, b)| a..b));
        }
        choices
    }
}

/// Report that no complete evidence group fits the item or output limit.
fn too_small() -> Error {
    Error::new(
        4,
        "BUDGET_TOO_SMALL",
        "Increase the budget or item limit to fit a complete evidence group.",
    )
}

/// Build a packet from ranked hits. Required concepts and their obligations must fit in full.
pub(crate) fn pack(index: &Index, req: &Resolved, ranked: &Ranked) -> Result<Rendered> {
    let fitter = Fitter {
        index,
        req,
        hits: ranked.hits.iter().map(|h| (h.doc, h)).collect(),
        scan: index.warnings(),
    };
    admit(&fitter, ranked, None)
}

/// Try mandatory groups first, then optional hits in rank order.
///
/// If the omission summary overflows the first pass, reserve its size on
/// the second pass. This lets smaller excerpts use the remaining budget.
fn admit(
    fitter: &Fitter<'_>,
    ranked: &Ranked,
    reserve: Option<&BTreeMap<&'static str, usize>>,
) -> Result<Rendered> {
    let index = fitter.index;
    let req = fitter.req;
    let can_admit = |trial: &State| {
        if let Some(reserve) = reserve {
            let mut projected = trial.clone();
            for (&why, &count) in reserve {
                let n = projected.omitted.entry(why).or_default();
                *n = (*n).max(count);
            }
            fitter.fit(&projected).is_some()
        } else {
            fitter.fit(trial).is_some()
        }
    };
    let mut state = State {
        omitted: ranked.gaps.clone(),
        ..State::default()
    };
    let mut accepted = Vec::new();
    let mut any_valid = false;
    for h in ranked
        .hits
        .iter()
        .filter(|h| h.required)
        .map(|h| (h.doc, h))
        .collect::<BTreeMap<_, _>>()
        .into_values()
        .chain(ranked.hits.iter().filter(|h| !h.required))
    {
        if state.picks.iter().any(|p| p.doc == h.doc) {
            continue;
        }
        let deps = match closure(index, h.doc, req) {
            Ok(group) => group,
            Err(reason) if h.required => {
                return Err(Error::required(format!(
                    "Cannot deliver {} ({reason}).",
                    index.docs[h.doc].id
                )));
            }
            Err(reason) => {
                state.omit(h.doc, reason);
                continue;
            }
        };
        any_valid = true;
        let mut trial = state.clone();
        let slot = trial.picks.len();
        trial.add(h.doc, h.required, h.redirects.clone());
        for (i, redirects) in deps {
            trial.add(i, true, redirects)
        }
        if trial.picks.len() > req.max_items {
            if h.required {
                return Err(too_small());
            }
            state.omit(h.doc, "item_limit");
            continue;
        }
        let mut fits = if h.required {
            fitter.fit(&trial).is_some()
        } else {
            can_admit(&trial)
        };
        if !fits && !h.required {
            for excerpt in fitter.excerpts(h, &ranked.terms) {
                trial.picks[slot].excerpt = Some(excerpt);
                if can_admit(&trial) {
                    fits = true;
                    break;
                }
            }
        }
        if fits {
            if !h.required {
                accepted.push((h.doc, state.picks));
            }
            state = trial;
        } else if h.required {
            return Err(too_small());
        } else {
            state.omit(h.doc, "budget");
        }
    }
    loop {
        if state.picks.is_empty() && !ranked.hits.is_empty() {
            return Err(if any_valid {
                too_small()
            } else {
                Error::required("No matching group has all required evidence.")
            });
        }
        if let Some(output) = fitter.fit(&state) {
            return Ok(output);
        }
        if reserve.is_none() && !state.omitted.is_empty() {
            return admit(fitter, ranked, Some(&state.omitted));
        }
        let Some((i, previous)) = accepted.pop() else {
            return Err(too_small());
        };
        state.picks = previous;
        state.omit(i, "budget");
    }
}
