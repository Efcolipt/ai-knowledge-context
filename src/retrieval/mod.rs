//! Select eligible concepts and resolve mandatory references.
//!
//! [`rank()`] orders candidates. The packet builder calls [`closure`] separately
//! because an optional hit and all of its obligations must fit together.

mod rank;
pub(crate) use rank::{Hit, Ranked, Strategy, micros, rank};
use {
    crate::{domain::*, index::Index, okf::Concept},
    std::collections::{BTreeMap, BTreeSet},
};

/// Return the first policy reason that excludes a concept, or `None` if it is eligible.
pub(crate) fn exclusion(doc: &Concept, req: &Resolved) -> Option<&'static str> {
    if !req.includes(&doc.alias) {
        return Some("out_of_scope");
    }
    match doc.status.as_str() {
        "draft" if !req.policy.allow_drafts => return Some("draft"),
        "deprecated" => return Some("deprecated"),
        "stable" | "draft" => {}
        _ => return Some("unknown_status"),
    }
    if doc.trust < req.policy.min_trust {
        return Some("trust");
    }
    if !req.policy.allow_stale && matches!(doc.freshness(req.as_of), "stale" | "malformed") {
        return Some("stale");
    }
    None
}

/// A policy decision whose failure can become an omission reason for optional evidence.
type PolicyResult<T> = std::result::Result<T, &'static str>;

/// Follow at most eight replacement links and retain the retired IDs for citations.
/// The caller still needs to check the destination against the request policy.
pub(crate) fn redirect(index: &Index, mut i: usize) -> PolicyResult<(usize, Vec<String>)> {
    let mut old = Vec::new();
    while index.docs[i].status == "deprecated" {
        let d = &index.docs[i];
        if old.contains(&d.id) {
            return Err("redirect_cycle");
        }
        if old.len() >= 8 {
            return Err("redirect_limit");
        }
        old.push(d.id.clone());
        i = *d
            .replacement
            .as_ref()
            .and_then(|id| index.ids.get(id))
            .ok_or("missing_replacement")?;
    }
    Ok((i, old))
}

/// Required document positions and their redirect chains, excluding the starting concept.
pub(crate) type Dependencies = BTreeMap<usize, Vec<String>>;

/// Traverse only validated same-bundle obligations. Dense IDs are in lexical
/// order, so shared dependencies have a single stable position.
pub(crate) fn closure(index: &Index, root: usize, req: &Resolved) -> PolicyResult<Dependencies> {
    /// Track the current recursion path separately from dependencies already collected.
    struct Visit<'a> {
        index: &'a Index,
        req: &'a Resolved,
        active: BTreeSet<usize>,
        all: Dependencies,
    }
    impl Visit<'_> {
        /// Reject a cycle on the active path and reuse shared dependencies across branches.
        fn add(&mut self, i: usize, old: Vec<String>) -> PolicyResult<()> {
            if self.active.contains(&i) {
                return Err("requirement_cycle");
            }
            if self.all.contains_key(&i) {
                return Ok(());
            }
            if self.all.len() >= 32 {
                return Err("requirement_limit");
            }
            let d = &self.index.docs[i];
            if d.invalid_requires {
                return Err("invalid_requirement");
            }
            self.active.insert(i);
            self.all.insert(i, old);
            for id in &d.requires {
                let target = *self.index.ids.get(id).ok_or("missing_requirement")?;
                let (next, old) = redirect(self.index, target)?;
                if exclusion(&self.index.docs[next], self.req).is_some() {
                    return Err("filtered_requirement");
                }
                self.add(next, old)?;
            }
            self.active.remove(&i);
            Ok(())
        }
    }
    let mut visit = Visit {
        index,
        req,
        active: BTreeSet::new(),
        all: BTreeMap::new(),
    };
    visit.add(root, Vec::new())?;
    visit.all.remove(&root);
    Ok(visit.all)
}
