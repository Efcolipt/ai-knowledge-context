//! Shared configuration, request types, snapshot data and wire errors.
//!
//! A [`Source`] records text read from disk. Its qualified concept ID is
//! assigned later, when the OKF reader interprets its bundle-relative path.

mod config;
mod request;
pub(crate) use {
    config::*,
    request::*,
    serde_json::{Value, json},
};
use {
    serde::{Deserialize, Serialize},
    sha2::{Digest, Sha256},
    time::{
        Date, OffsetDateTime, UtcOffset, format_description::well_known::Rfc3339,
        macros::format_description,
    },
};

/// Ranking revision recorded in packets and version reports.
pub(crate) const RANKING: &str = "lexical-v2";
/// Reviewed OKF manifest embedded in the binary at compile time.
pub(crate) const PIN: &str = include_str!("../../compat/okf.lock.toml");

/// The OKF version and exact upstream revision used for this build.
#[derive(Deserialize)]
pub(crate) struct Profile {
    pub version: String,
    pub commit: String,
}

/// Read the embedded manifest without accessing a checkout at runtime.
pub(crate) fn profile() -> Profile {
    toml::from_str(PIN).expect("the embedded OKF pin must be valid")
}

/// Shared failure type for operations that can abort a command.
pub(crate) type Result<T> = std::result::Result<T, Error>;

/// A workspace or command failure that serializes as an `error.v1` object.
///
/// Use [`Self::code`] for programmatic handling and [`Self::message`] for display.
#[derive(Debug, thiserror::Error, Serialize)]
#[error("{code}: {message}")]
pub struct Error {
    schema: &'static str,
    /// Machine-readable identifier, such as `SNAPSHOT_MISMATCH`.
    pub code: &'static str,
    /// Exit status the CLI returns for this failure.
    pub exit: u8,
    /// Human-readable explanation of the failure.
    pub message: String,
    /// Additional diagnostics, such as individual findings from a bundle check.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<Value>,
}

impl Error {
    /// Construct an `error.v1` failure with its CLI exit status and machine-readable code.
    pub(crate) fn new(exit: u8, code: &'static str, message: impl Into<String>) -> Self {
        Self {
            schema: "error.v1",
            code,
            exit,
            message: message.into(),
            details: None,
        }
    }

    /// Attach a report for callers that need more than the summary message.
    pub(crate) fn details(mut self, details: Value) -> Self {
        self.details = Some(details);
        self
    }

    /// Report invalid arguments or request fields with exit status 2.
    pub(crate) fn usage(message: impl Into<String>) -> Self {
        Self::new(2, "USAGE", message)
    }

    /// Distinguish workspace configuration errors from invalid command arguments.
    pub(crate) fn config(message: impl Into<String>) -> Self {
        Self::new(2, "BAD_CONFIG", message)
    }

    /// Report a resource ceiling that prevents further processing.
    pub(crate) fn limit(message: impl Into<String>) -> Self {
        Self::new(5, "LIMIT_EXCEEDED", message)
    }

    /// Reject a path that violates workspace containment rules.
    pub(crate) fn outside() -> Self {
        Self::new(
            3,
            "OUTSIDE_ROOT",
            "Use a confined relative path without symlinks or traversal.",
        )
    }

    /// Report a missing or ineligible member of a mandatory evidence group.
    pub(crate) fn required(message: impl Into<String>) -> Self {
        Self::new(4, "REQUIRED_UNAVAILABLE", message)
    }

    /// Report an empty lookup when the caller requires a match.
    pub(crate) fn no_match() -> Self {
        Self::new(4, "NO_MATCH", "No eligible concept matched the request.")
    }

    /// Report the I/O error kind without exposing OS-specific filenames from the source error.
    pub(crate) fn io(action: &str, e: std::io::Error) -> Self {
        Self::new(3, "IO", format!("{action} ({})", e.kind()))
    }
}

/// A source location and finding retained for checks or packet warnings.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct Diagnostic {
    pub code: &'static str,
    pub severity: &'static str,
    pub layer: &'static str,
    pub file: String,
    pub line: usize,
    pub column: usize,
    pub message: String,
}

impl Diagnostic {
    /// Treat conformance findings as errors and default other layers to warnings.
    pub fn new(
        file: &str,
        line: usize,
        code: &'static str,
        layer: &'static str,
        message: impl Into<String>,
    ) -> Self {
        Self {
            code,
            severity: if layer == "conformance" {
                "error"
            } else {
                "warning"
            },
            layer,
            file: file.to_owned(),
            line,
            column: 1,
            message: message.into(),
        }
    }

    /// Associate a finding with the concept that contributed it to a packet.
    pub fn warning(&self, id: &str) -> Value {
        json!({"code":self.code,"message":self.message,"id":id})
    }
}

/// Encode the digest of the supplied bytes as lowercase hexadecimal.
pub(crate) fn sha256(bytes: impl AsRef<[u8]>) -> String {
    hex::encode(Sha256::digest(bytes))
}

/// Convert through Value so the default BTreeMap ordering also applies to structs.
pub(crate) fn json_line(value: &impl Serialize) -> String {
    let mut value = serde_json::to_value(value).expect("wire values serialize");
    value.sort_all_objects();
    let mut out = value.to_string();
    out.push('\n');
    out
}

/// Parse an RFC 3339 instant with an explicit offset and normalize it to UTC.
pub(crate) fn instant(s: &str) -> Option<OffsetDateTime> {
    if !matches!(s.as_bytes().get(10), Some(b'T' | b't')) {
        return None;
    }
    OffsetDateTime::parse(s, &Rfc3339)
        .ok()?
        .checked_to_offset(UtcOffset::UTC)
        .filter(|t| (0..=9999).contains(&t.year()))
}

/// Accept a calendar date in the exact `YYYY-MM-DD` form.
pub(crate) fn date(s: &str) -> Option<Date> {
    if s.len() != 10 {
        return None;
    }
    Date::parse(s, format_description!("[year]-[month]-[day]")).ok()
}

/// Accept either a full instant or a calendar date interpreted at midnight UTC.
pub(crate) fn timestamp(s: &str) -> Option<OffsetDateTime> {
    instant(s).or_else(|| date(s).map(|d| d.midnight().assume_utc()))
}

/// Format a validated instant in UTC for wire reports.
pub(crate) fn utc(t: OffsetDateTime) -> String {
    t.to_offset(UtcOffset::UTC)
        .format(&Rfc3339)
        .expect("validated UTC instant")
}

/// Check the shared ASCII naming rules for bundle aliases and roles.
pub(crate) fn identifier(name: &str) -> bool {
    name.len() <= 32
        && name.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
        && name
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
}

/// Check a slash-separated relative path before any filesystem traversal.
pub(crate) fn relative(path: &str) -> bool {
    !path.contains('\\')
        && !path.chars().any(char::is_control)
        && !path.split('/').any(|p| matches!(p, "" | "." | ".."))
        && !matches!(path.as_bytes(), [b'a'..=b'z' | b'A'..=b'Z', b':', ..])
}

/// Validate the `alias:path` syntax independently of whether a concept exists.
pub(crate) fn qualified(id: &str) -> bool {
    id.split_once(':')
        .is_some_and(|(alias, path)| identifier(alias) && relative(path))
}

/// Normalize separators and redundant components in a workspace-relative code hint.
pub(crate) fn code_path(path: &str) -> Result<String> {
    let slash = path.replace('\\', "/");
    if slash.starts_with('/') || slash.chars().any(char::is_control) {
        return Err(Error::usage(
            "Use workspace-relative code paths without control characters.",
        ));
    }
    let path = slash
        .split('/')
        .filter(|s| !matches!(*s, "" | "."))
        .collect::<Vec<_>>()
        .join("/");
    if !relative(&path) {
        return Err(Error::usage(
            "Invalid path. Supply workspace-relative paths without traversal.",
        ));
    }
    Ok(path)
}

/// Resolved commit IDs and the workspace-relative paths changed between them.
#[derive(Clone, Debug)]
pub(crate) struct Comparison {
    pub base: String,
    pub head: String,
    pub paths: Vec<String>,
}

/// Markdown sources and the entry set captured during the same scan.
pub(crate) struct Snapshot {
    pub id: String,
    pub files: Vec<Source>,
    /// Bundle alias and local path pairs used to resolve links without further I/O.
    pub entries: std::collections::BTreeSet<(String, String)>,
}

/// A UTF-8 Markdown file with its original content digest.
pub(crate) struct Source {
    pub alias: String,
    /// Path relative to the bundle root, including the `.md` suffix.
    pub path: String,
    pub file: String,
    pub hash: String,
    /// Original text before frontmatter removal or newline trimming.
    pub raw: String,
}
