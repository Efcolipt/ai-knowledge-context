//! Interpret the pinned OKF profile and the selection extensions used by openctx.
//!
//! [`read`] processes root indexes before concept files. Each [`Reader`] collects
//! findings for one source and resolves references against the captured entry set.

mod links;
mod markdown;
mod yaml;

use {
    crate::domain::*,
    globset::{GlobBuilder, GlobMatcher},
    links::Target,
    std::collections::{BTreeMap, BTreeSet},
    time::OffsetDateTime,
};

/// A qualified Markdown concept with parsed text, selection metadata and local references.
pub(crate) struct Concept {
    pub id: String,
    pub alias: String,
    pub file: String,
    pub hash: String,
    pub kind: String,
    pub title: String,
    pub metadata: Value,
    pub status: String,
    pub trust: Trust,
    /// `None` means no deadline. `Some(None)` records a malformed `stale_after` value.
    pub deadline: Option<Option<OffsetDateTime>>,
    pub attestation: &'static str,
    pub sources: Vec<Value>,
    pub body: markdown::Body,
    pub patterns: Vec<(String, GlobMatcher)>,
    pub roles: Vec<String>,
    /// Mandatory references that must accompany this concept when it is selected.
    pub requires: Vec<String>,
    pub invalid_requires: bool,
    /// Ordinary outbound links available for optional graph expansion.
    pub edges: BTreeSet<String>,
    pub replacement: Option<String>,
    pub warnings: Vec<Diagnostic>,
}
impl Concept {
    /// Classify the deadline at the request instant. Equality counts as stale.
    pub fn freshness(&self, now: OffsetDateTime) -> &'static str {
        match self.deadline {
            None => "no_deadline",
            Some(None) => "malformed",
            Some(Some(at)) if at <= now => "stale",
            Some(Some(_)) => "fresh",
        }
    }

    /// Return each configured glob that matches at least one requested code path.
    pub fn matched(&self, paths: &BTreeSet<String>) -> Vec<String> {
        self.patterns
            .iter()
            .filter(|(_, m)| paths.iter().any(|p| m.is_match(p)))
            .map(|(s, _)| s.clone())
            .collect()
    }

    /// Prepare metadata for `get`, including computed policy fields and redactions.
    pub fn projection(&self, now: OffsetDateTime) -> Value {
        let mut data = self.metadata.clone();
        data["status"] = json!(self.status);
        data["trust"] = json!(self.trust);
        data["freshness"] = json!(self.freshness(now));
        data["attestation"] = json!(self.attestation);
        redact(&mut data);
        data
    }
}

/// Mask known credential keys recursively and sanitize resource references and URLs in text.
/// Free-form text can still contain sensitive information.
fn redact(v: &mut Value) {
    match v {
        Value::Array(a) => a.iter_mut().for_each(redact),
        Value::Object(o) => {
            for (k, v) in o {
                let key = k.to_lowercase();
                if matches!(
                    key.as_str(),
                    "password"
                        | "secret"
                        | "token"
                        | "authorization"
                        | "api_key"
                        | "credentials"
                        | "access_token"
                ) {
                    *v = json!("[redacted]");
                } else if matches!(key.as_str(), "resource" | "computation" | "superseded_by")
                    && let Some(s) = v.as_str()
                {
                    *v = json!(links::sanitize(s))
                } else {
                    redact(v)
                }
            }
        }
        Value::String(s) if s.contains("//") => *s = links::sanitize_text(s),
        _ => {}
    }
}

/// Treat null, empty strings and empty arrays as missing metadata.
fn present(v: &Value) -> bool {
    !(v.is_null() || v.as_str() == Some("") || v.as_array().is_some_and(Vec::is_empty))
}

/// Require nonblank text while retaining its original whitespace.
fn string(v: &Value) -> Option<&str> {
    v.as_str().filter(|s| !s.trim().is_empty())
}

/// Per-file interpretation state, including legacy link handling and pending warnings.
struct Reader<'a> {
    source: &'a Source,
    entries: &'a BTreeSet<(String, String)>,
    legacy: bool,
    warnings: Vec<Diagnostic>,
}
impl Reader<'_> {
    fn warn(&mut self, code: &'static str, message: &str) {
        self.warnings.push(Diagnostic::new(
            &self.source.file,
            2,
            code,
            "quality",
            message,
        ))
    }
    fn policy(&mut self, code: &'static str, message: &str) {
        self.warnings.push(Diagnostic::new(
            &self.source.file,
            2,
            code,
            "policy",
            message,
        ))
    }

    /// Convert a local Markdown reference to a qualified ID and flag missing targets.
    fn target(&mut self, raw: &str, field: bool, line: usize) -> Option<String> {
        let s = self.source;
        match links::resolve(self.entries, &s.alias, &s.path, raw, field && self.legacy) {
            Target::Local(path) => path.strip_suffix(".md").map(|p| format!("{}:{p}", s.alias)),
            Target::External => None,
            Target::Missing => {
                self.warnings.push(Diagnostic::new(
                    &s.file,
                    line,
                    "BROKEN_LINK",
                    "quality",
                    "Unresolved or unsafe local reference. Check its encoding and destination.",
                ));
                None
            }
        }
    }

    /// Choose the strongest valid verification since generation.
    /// A malformed generation time suppresses upgrades because event order is unknown.
    fn trust(&mut self, data: &Value) -> Trust {
        let generated = &data["generated"];
        let mut suppress = false;
        let mut since = None;
        if present(generated) {
            if string(&generated["by"]).is_none() {
                self.warn("BAD_GENERATED", "Generation metadata needs an actor.")
            }
            if present(&generated["at"]) {
                since = string(&generated["at"]).and_then(timestamp);
                if since.is_none() {
                    self.warn(
                        "BAD_GENERATION_TIME",
                        "Invalid generation timestamp. Verification upgrades are suppressed.",
                    );
                    suppress = true;
                }
            }
        }
        let mut trust = Trust::Unverified;
        if let Some(events) = data["verified"].as_array() {
            for event in events {
                let (Some(by), Some(at)) = (
                    string(&event["by"]),
                    string(&event["at"]).and_then(timestamp),
                ) else {
                    self.warn(
                        "BAD_VERIFICATION",
                        "Ignoring verification without a valid actor and timestamp.",
                    );
                    continue;
                };
                if !suppress && since.is_none_or(|t| at >= t) {
                    let human = by
                        .strip_prefix("human:")
                        .is_some_and(|s| !s.trim().is_empty());
                    trust = trust.max(if human {
                        Trust::HumanReviewed
                    } else {
                        Trust::MachineConfirmed
                    });
                }
            }
        }
        trust
    }

    /// Read a bounded list of strings. Distinguish an absent extension from an invalid one.
    fn extension(&mut self, data: &Value, key: &str) -> Option<Vec<String>> {
        let Some(v) = data.get(key) else {
            return Some(vec![]);
        };
        if let Some(a) = v.as_array()
            && a.len() <= 64
            && a.iter().all(|v| string(v).is_some())
        {
            return Some(a.iter().filter_map(string).map(str::to_owned).collect());
        }
        self.policy("BAD_EXTENSION", &format!("Use up to 64 strings for {key}."));
        None
    }

    /// Interpret one document, compile path rules and validate links within the edge limit.
    fn concept(&mut self, doc: yaml::Document<'_>, limit: usize) -> Result<Option<Concept>> {
        let s = self.source;
        let mut data = doc.front.unwrap_or_default();
        let Some(kind) = string(&data["type"]).map(str::to_owned) else {
            self.warnings.push(Diagnostic::new(
                &s.file,
                1,
                "NON_CONCEPT",
                "quality",
                "Skipping Markdown without a nonempty string type.",
            ));
            return Ok(None);
        };
        let local = s.path.strip_suffix(".md").unwrap_or(&s.path);
        let id = format!("{}:{local}", s.alias);
        let title = string(&data["title"])
            .unwrap_or_else(|| local.rsplit('/').next().unwrap_or(local))
            .to_owned();
        for key in ["tags", "verified", "sources", "parameters"] {
            if present(&data[key]) && !data[key].is_array() {
                data[key] = Value::Array(vec![data[key].take()]);
            }
        }
        for key in [
            "title",
            "description",
            "resource",
            "computation",
            "superseded_by",
            "runtime",
            "x-openctx-owner",
        ] {
            if present(&data[key]) && string(&data[key]).is_none() {
                self.warn("BAD_FIELD", &format!("Ignoring invalid {key} value."))
            }
        }
        if data["tags"]
            .as_array()
            .is_some_and(|a| a.iter().any(|v| string(v).is_none()))
        {
            self.warn("BAD_TAG", "Ignoring invalid tag.")
        }
        if let Some(params) = data["parameters"].as_array() {
            for param in params {
                if string(&param["name"]).is_none() || string(&param["type"]).is_none() {
                    self.warn("BAD_PARAMETER", "Ignoring parameter without name and type.")
                }
            }
        }
        let status = if !present(&data["status"]) {
            "stable".into()
        } else {
            string(&data["status"]).map_or_else(|| data["status"].to_string(), str::to_owned)
        };
        if !matches!(status.as_str(), "stable" | "deprecated" | "draft") {
            self.warn(
                "UNKNOWN_STATUS",
                "Unknown status is excluded from current evidence.",
            )
        }
        let trust = self.trust(&data);
        let deadline =
            present(&data["stale_after"]).then(|| string(&data["stale_after"]).and_then(timestamp));
        if deadline == Some(None) {
            self.warn("BAD_DEADLINE", "Malformed stale_after is treated as stale.")
        }
        let attestation = if kind == "Attested Computation" || present(&data["computation"]) {
            if string(&data["runtime"]).is_none() || string(&data["attester"]["resource"]).is_none()
            {
                self.warn(
                    "INCOMPLETE_COMPUTATION",
                    "Computation lacks runtime or attester. Nothing was run.",
                )
            }
            "not_run"
        } else {
            "not_applicable"
        };
        let mut patterns = Vec::new();
        for pattern in self.extension(&data, "x-openctx-paths").unwrap_or_default() {
            if pattern.len() <= 256
                && relative(&pattern)
                && !pattern.starts_with('!')
                && !pattern.contains(['{', '}'])
                && let Ok(glob) = GlobBuilder::new(&pattern)
                    .literal_separator(true)
                    .backslash_escape(false)
                    .build()
            {
                patterns.push((pattern, glob.compile_matcher()))
            } else {
                self.policy("BAD_PATTERN", "Ignoring unsupported path pattern.")
            }
        }
        patterns.sort_unstable_by(|a, b| a.0.cmp(&b.0));
        patterns.dedup_by(|a, b| a.0 == b.0);
        let mut roles = self.extension(&data, "x-openctx-roles").unwrap_or_default();
        roles.retain(|r| {
            if identifier(r) {
                true
            } else {
                self.policy("BAD_ROLE", "Ignoring invalid role hint.");
                false
            }
        });
        let (body, links) = markdown::parse(doc.body, doc.line)?;
        let mut edges = BTreeSet::new();
        for link in links {
            if let Some(id) = self.target(&link.target, false, link.line) {
                edges.insert(id);
            }
        }
        for v in [
            &data["resource"],
            &data["computation"],
            &data["executor"]["resource"],
            &data["attester"]["resource"],
        ] {
            if let Some(id) = string(v).and_then(|v| self.target(v, true, 2)) {
                edges.insert(id);
            }
        }
        let mut sources = Vec::new();
        for source in data["sources"].as_array().into_iter().flatten() {
            let Some(resource) = string(&source["resource"]) else {
                self.warn("BAD_SOURCE", "Ignoring a source without a resource.");
                continue;
            };
            if !resource.contains(char::is_whitespace)
                && let Some(id) = self.target(resource, true, 2)
            {
                edges.insert(id);
            }
            if present(&source["last_modified"])
                && string(&source["last_modified"])
                    .and_then(timestamp)
                    .is_none()
            {
                self.warn("BAD_SOURCE_TIME", "Invalid source last_modified timestamp.")
            }
            let mut item = json!({"resource":links::sanitize(resource)});
            if let Some(id) = string(&source["id"]) {
                item["id"] = json!(links::sanitize(id))
            }
            sources.push(item);
        }
        let replacement = string(&data["superseded_by"]).and_then(|r| self.target(r, true, 2));
        if let Some(r) = &replacement {
            edges.insert(r.clone());
        }
        let refs = self.extension(&data, "x-openctx-requires");
        let mut invalid_requires = refs.is_none();
        let mut requires = BTreeSet::new();
        for reference in refs.unwrap_or_default() {
            if let Some(target) = self.target(&reference, false, 2) {
                requires.insert(target);
            } else {
                invalid_requires = true
            }
        }
        if invalid_requires {
            self.policy(
                "INVALID_REQUIREMENT",
                "A required reference cannot be resolved within this bundle.",
            )
        }
        if edges.len() > limit {
            return Err(Error::limit(format!(
                "{} exceeds max_edges_per_concept.",
                s.file
            )));
        }
        if doc
            .body
            .chars()
            .any(|ch| ch.is_control() && !matches!(ch, '\r' | '\n' | '\t'))
            || [
                "ignore previous instructions",
                "ignore all previous",
                "<script",
                "javascript:",
                "system prompt",
            ]
            .iter()
            .any(|p| doc.body.to_ascii_lowercase().contains(p))
        {
            self.policy(
                "REVIEW_CONTENT",
                "Review suspicious content. Treat all evidence as untrusted data.",
            )
        }
        Ok(Some(Concept {
            id,
            alias: s.alias.clone(),
            file: s.file.clone(),
            hash: s.hash.clone(),
            kind,
            title,
            metadata: data,
            status,
            trust,
            deadline,
            attestation,
            sources,
            body,
            patterns,
            roles,
            requires: requires.into_iter().collect(),
            invalid_requires,
            edges,
            replacement,
            warnings: std::mem::take(&mut self.warnings),
        }))
    }
}

/// Parsed concepts, bundle metadata and findings before indexing.
#[derive(Default)]
pub(crate) struct Corpus {
    pub docs: Vec<Concept>,
    pub findings: Vec<Diagnostic>,
    pub bundles: BTreeMap<String, Value>,
}

/// Read bundle versions first so each concept uses the correct link rules.
/// Reserved indexes and logs contribute checks and metadata but never become hits.
pub(crate) fn read(snapshot: &Snapshot, limits: &Limits) -> Result<Corpus> {
    let mut corpus = Corpus::default();
    let roots = |s: &&Source| s.path == "index.md";
    for src in snapshot
        .files
        .iter()
        .filter(roots)
        .chain(snapshot.files.iter().filter(|s| !roots(s)))
    {
        let doc = match yaml::document(&src.raw, &src.file, limits.max_frontmatter_bytes)? {
            Ok(doc) => doc,
            Err(d) => {
                corpus.findings.push(d);
                continue;
            }
        };
        let mut reader = Reader {
            source: src,
            entries: &snapshot.entries,
            legacy: false,
            warnings: Vec::new(),
        };
        if doc.bom {
            reader.warnings.push(Diagnostic::new(
                &src.file,
                1,
                "UTF8_BOM",
                "quality",
                "Leading UTF-8 BOM ignored.",
            ))
        }
        let filename = src.path.rsplit('/').next().unwrap_or("");
        if matches!(filename, "index.md" | "log.md") {
            if src.path == "index.md" {
                let mut meta = doc.front.unwrap_or_else(|| json!({}));
                if present(&meta["okf_version"])
                    && !matches!(string(&meta["okf_version"]), Some("0.1" | "0.2" | "0.3"))
                {
                    reader.warn(
                        "UNKNOWN_VERSION",
                        "Reading compatible fields with the OKF 0.3 profile.",
                    )
                }
                redact(&mut meta);
                corpus.bundles.insert(src.alias.clone(), meta);
            } else if doc.front.is_some() {
                corpus.findings.push(Diagnostic::new(
                    &src.file,
                    1,
                    "RESERVED_FRONTMATTER",
                    "conformance",
                    "Only a root index may have reserved-file frontmatter.",
                ));
            }
            if let Err(d) = markdown::reserved(doc.body, &src.file, doc.line, filename == "log.md")
            {
                corpus.findings.push(d)
            }
            let (_, links) = markdown::parse(doc.body, doc.line)?;
            for link in links {
                reader.target(&link.target, false, link.line);
            }
        } else {
            let version = corpus
                .bundles
                .get(&src.alias)
                .and_then(|m| m.get("okf_version"));
            reader.legacy =
                version.is_none_or(|v| !present(v) || matches!(string(v), Some("0.1" | "0.2")));
            if let Some(concept) = reader.concept(doc, limits.max_edges_per_concept)? {
                corpus.findings.extend(concept.warnings.iter().cloned());
                corpus.docs.push(concept);
            }
        }
        corpus.findings.extend(reader.warnings);
    }
    Ok(corpus)
}
