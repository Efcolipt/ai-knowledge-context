//! Coordinate workspace loading, selection, diagnostics and reporting.
//!
//! [`Workspace::load`] builds a reusable index. [`Workspace::deliver`] checks
//! the snapshot before ranking candidates and fitting the output packet.

use {
    crate::{
        adapters::{fs, git},
        domain::*,
        index::Index,
        packet::{self, Rendered},
        retrieval::{self, Strategy},
    },
    std::{
        collections::{BTreeMap, BTreeSet},
        path::Path,
    },
    time::OffsetDateTime,
};

/// An in-memory index of one workspace's configuration and knowledge bundles.
///
/// Open the workspace once to reuse its snapshot across calls to [`Self::pack`].
/// Changes on disk become visible only after you open a new workspace.
pub struct Workspace {
    pub(crate) index: Index,
}
impl Workspace {
    /// Find the nearest `openctx.toml` starting at `cwd` and index all its bundles.
    ///
    /// Discovery includes the first ancestor containing a `.git` entry and stops
    /// there. Bundle paths are relative to the configuration file's directory.
    ///
    /// # Errors
    ///
    /// Returns an error if discovery, configuration parsing, scanning or indexing
    /// fails. Some document errors are collected during indexing and reported
    /// when [`Self::pack`] checks the snapshot.
    pub fn open(cwd: &Path) -> Result<Self> {
        let absolute = cwd
            .canonicalize()
            .map_err(|e| Error::io("Cannot open workspace", e))?;
        Self::load(fs::discover(&absolute, None, None)?)
    }

    /// Scan the resolved project once and build its in-memory index.
    pub(crate) fn load(project: fs::Project) -> Result<Self> {
        let snapshot = fs::scan(&project)?;
        Ok(Self {
            index: Index::build(snapshot, project.config)?,
        })
    }
    /// Render a `request.v1` JSON string against this workspace's snapshot.
    ///
    /// Supply at least one of `task`, `paths` or `required`. The output is Markdown
    /// by default. Set `format` to `"json"` for a `packet.v1` object. An empty
    /// match can be a successful result.
    ///
    /// Set `as_of` to an RFC 3339 instant for repeatable freshness decisions.
    /// Otherwise each call uses the current time. To check a previous packet's
    /// snapshot, pass its `snapshot_id` as `expect_snapshot` after reopening.
    ///
    /// The budget covers the serialized packet, including its final newline.
    /// Use `max_bytes` or, with the `tokenizer` feature, supply `budget` and
    /// `"tokenizer": "cl100k_base"` together.
    ///
    /// # Errors
    ///
    /// Returns an error for an invalid request, a mismatched snapshot, bundle
    /// errors, unavailable required evidence or an insufficient budget.
    ///
    /// ```
    /// use openctx::Workspace;
    /// use std::path::Path;
    ///
    /// # fn main() -> Result<(), openctx::Error> {
    /// let workspace = Workspace::open(Path::new("examples/delivery"))?;
    /// let error = workspace.pack(r#"{"schema":"request.v1"}"#).unwrap_err();
    /// assert_eq!(error.code, "USAGE");
    /// assert_eq!(error.exit, 2);
    /// # Ok(())
    /// # }
    /// ```
    pub fn pack(&self, request: &str) -> Result<String> {
        let req = decode(request)?.resolve(&self.index.config, OffsetDateTime::now_utc(), None)?;
        Ok(self.deliver(&req, false, false)?.bytes)
    }

    /// Reject a snapshot with conformance errors and attach its findings to the error.
    pub(crate) fn complete(&self) -> Result<()> {
        if self.index.errors().next().is_some() {
            return Err(Error::new(
                5,
                "CHECK_FAILED",
                "Malformed bundle. Run openctx check for details.",
            )
            .details(json!({"findings":self.index.findings})));
        }
        Ok(())
    }

    /// Enforce snapshot and completeness requirements before ranking and packing.
    /// `require_match` applies to the evidence that actually fits in the packet.
    pub(crate) fn deliver(
        &self,
        req: &Resolved,
        partial: bool,
        require_match: bool,
    ) -> Result<Rendered> {
        req.verify(&self.index.snapshot)?;
        if !partial {
            self.complete()?;
        }
        let ranked = retrieval::rank(&self.index, req, Strategy::Full, false)?;
        let rendered = packet::pack(&self.index, req, &ranked)?;
        if require_match && rendered.ids.is_empty() {
            return Err(Error::no_match());
        }
        Ok(rendered)
    }

    /// Combine index findings with time-dependent policy checks and optional Git impact.
    /// Strict mode treats warnings as failures and preserves the report in the error.
    pub(crate) fn check(&self, req: &Resolved, strict: bool) -> Result<Value> {
        let index = &self.index;
        let findings = policy_findings(index, req);
        let counts = |level: &str| findings.iter().filter(|d| d.severity == level).count();
        let errors = counts("error");
        let warnings = counts("warning");
        let mut report = json!({"schema":"check.v1","snapshot_id":index.snapshot,"files_checked":index.markdown_files.len(),
            "okf_version":profile().version,"bundles":index.bundles,"as_of":utc(req.as_of),
            "counts":{"errors":errors,"warnings":warnings,"info":counts("info"),"concepts":index.docs.len()},"findings":findings});
        if req.comparison.is_some() {
            report["impact"] = self.impact(req)?;
        }
        if errors > 0 || strict && warnings > 0 {
            return Err(Error::new(
                5,
                "CHECK_FAILED",
                format!("Check found {errors} errors and {warnings} warnings."),
            )
            .details(report));
        }
        Ok(report)
    }

    /// Report ranked hits before packet fitting. Audit mode includes filtered states in scope.
    pub(crate) fn search(
        &self,
        req: &Resolved,
        audit: bool,
        limit: usize,
        require_match: bool,
    ) -> Result<Value> {
        let index = &self.index;
        let ranked = retrieval::rank(index, req, Strategy::Full, audit)?;
        let mut matches = Vec::new();
        for hit in ranked.hits.iter().take(limit) {
            let d = &index.docs[hit.doc];
            let mut item = json!({"id":d.id,"file":d.file,"title":d.title,"status":d.status,"trust":d.trust,
                "freshness":d.freshness(req.as_of),"score_micros":hit.score(),"reasons":hit.reasons(false)});
            if req.explain {
                item["explain"] = hit.explain()
            }
            if !hit.redirects.is_empty() {
                item["redirects"] = json!(hit.redirects)
            }
            matches.push(item);
        }
        if matches.is_empty() && require_match {
            return Err(Error::no_match());
        }
        Ok(
            json!({"schema":"search.v1","as_of":utc(req.as_of),"snapshot_id":index.snapshot,
            "outcome":if matches.is_empty(){"empty"}else{"ok"},"matches":matches,"omitted":ranked.gaps,"warnings":index.warnings()}),
        )
    }

    /// Look up a qualified ID. The original view skips redirects and policy filtering
    /// while retaining the request's bundle scope.
    pub(crate) fn get(&self, req: &Resolved, id: &str, original: bool) -> Result<Value> {
        if !qualified(id) {
            return Err(Error::usage("Use a qualified concept ID."));
        }
        let index = &self.index;
        let missing = |why: &str| Error::new(4, "NO_MATCH", format!("Cannot read {id} ({why})."));
        let &i = index.ids.get(id).ok_or_else(|| {
            index.errors().next().map_or_else(Error::no_match, |_| {
                missing("not found, and malformed files were excluded")
            })
        })?;
        if !req.includes(&index.docs[i].alias) {
            return Err(Error::no_match());
        }
        let (i, redirects) = if original {
            (i, vec![])
        } else {
            retrieval::redirect(index, i).map_err(missing)?
        };
        let d = &index.docs[i];
        if !original && let Some(why) = retrieval::exclusion(d, req) {
            return Err(missing(why));
        }
        let mut result = json!({"schema":"get.v1","snapshot_id":index.snapshot,"as_of":utc(req.as_of),
            "id":d.id,"file":d.file,"sha256":d.hash,"metadata":d.projection(req.as_of),"body":d.body.text,"warnings":d.warnings,
            "links":d.edges,"body_line":d.body.line});
        if !redirects.is_empty() {
            result["redirects"] = json!(redirects)
        }
        Ok(result)
    }

    /// Map changed paths to matching rules and the rules that link to or require them.
    /// Missing and malformed Markdown files under configured roots are reported separately.
    pub(crate) fn impact(&self, req: &Resolved) -> Result<Value> {
        let index = &self.index;
        let mut unresolved = BTreeSet::new();
        for path in &req.paths {
            if path.ends_with(".md")
                && index
                    .config
                    .bundles
                    .iter()
                    .any(|b| b.root == "." || path.starts_with(&format!("{}/", b.root)))
            {
                unresolved.insert(path.as_str());
            }
        }
        let mut direct = BTreeMap::new();
        let mut indirect = BTreeMap::<usize, Vec<&str>>::new();
        let describe = |i: usize| {
            let d = &index.docs[i];
            json!({"id":d.id,"file":d.file,"owner":d.metadata["x-openctx-owner"].as_str(),"status":d.status})
        };
        for (i, d) in index.docs.iter().enumerate() {
            let file_changed = unresolved.remove(d.file.as_str());
            let patterns = d.matched(&req.paths);
            if file_changed || !patterns.is_empty() {
                let mut v = describe(i);
                v["patterns"] = json!(patterns);
                v["file_changed"] = json!(file_changed);
                direct.insert(i, v);
                for &j in &index.reverse[i] {
                    indirect.entry(j).or_default().push(&d.id);
                }
            }
        }
        unresolved.retain(|path| {
            !index.markdown_files.contains(*path) || index.errors().any(|d| d.file == **path)
        });
        let inbound: Vec<_> = indirect
            .into_iter()
            .filter(|(i, _)| !direct.contains_key(i))
            .map(|(i, ids)| {
                let mut item = describe(i);
                item["references"] = json!(ids);
                item
            })
            .collect();
        Ok(
            json!({"schema":"impact.v1","snapshot_id":index.snapshot,"paths":req.paths,
            "code_base":req.comparison.as_ref().map(|r|&r.base),"code_ref":req.comparison.as_ref().map(|r|&r.head),
            "scope":if req.comparison.is_some(){"Committed changes and explicit paths. Unstaged and untracked changes are excluded. Knowledge is local."}else{"Explicit paths and local knowledge."},
            "direct":direct.into_values().collect::<Vec<_>>(),"indirect":inbound,"unresolved":unresolved,"warnings":index.warnings()}),
        )
    }
}

/// Decode a request and report syntax locations without echoing private task text.
pub(crate) fn decode(text: &str) -> Result<Request> {
    let request: Request = serde_json::from_str(text).map_err(|e| {
        Error::usage(format!(
            "Invalid request.v1 field or JSON syntax at line {}, column {}.",
            e.line(),
            e.column()
        ))
    })?;
    Ok(request)
}

/// Compare commits only when a base was supplied, defaulting the end revision to `HEAD`.
pub(crate) fn comparison(
    project: &fs::Project,
    base: Option<&str>,
    head: Option<&str>,
) -> Result<Option<Comparison>> {
    base.map(|base| git::compare(&project.root, base, head.unwrap_or("HEAD")))
        .transpose()
}

/// Add redirect, dependency and freshness findings in a stable source order.
fn policy_findings(index: &Index, req: &Resolved) -> Vec<Diagnostic> {
    let mut out = index.findings.clone();
    for (i, d) in index.docs.iter().enumerate() {
        if d.status == "deprecated" && crate::retrieval::redirect(index, i).is_err() {
            out.push(Diagnostic::new(
                &d.file,
                2,
                "BROKEN_REDIRECT",
                "policy",
                "Retired concept has no usable replacement chain.",
            ));
        }
        if !d.requires.is_empty()
            && !d.invalid_requires
            && let Err(reason) = crate::retrieval::closure(index, i, req)
        {
            out.push(Diagnostic::new(
                &d.file,
                2,
                "REQUIRED_UNAVAILABLE",
                "policy",
                format!("Check required references ({reason})."),
            ));
        }
        if matches!(d.freshness(req.as_of), "stale") || d.status == "draft" {
            let mut info = Diagnostic::new(
                &d.file,
                2,
                "POLICY_STATE",
                "policy",
                format!("Status {}, freshness {}.", d.status, d.freshness(req.as_of)),
            );
            info.severity = "info";
            out.push(info);
        }
    }
    out.sort_by(|a, b| {
        (&a.file, a.line, a.column, a.code).cmp(&(&b.file, b.line, b.column, b.code))
    });
    out
}
