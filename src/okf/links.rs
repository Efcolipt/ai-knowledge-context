//! Resolve references against captured bundle entries without accessing the network or disk.

use {percent_encoding::percent_decode_str, std::collections::BTreeSet};

/// A local entry, an unresolved path or a reference outside local lookup.
pub(super) enum Target {
    External,
    Missing,
    Local(String),
}

/// Recognize a scheme or network-path reference before resolving local components.
fn external(s: &str) -> bool {
    s.starts_with("//")
        || s.split_once(':').is_some_and(|(scheme, _)| {
            scheme
                .as_bytes()
                .first()
                .is_some_and(u8::is_ascii_alphabetic)
                && scheme
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"+.-".contains(&b))
        })
}

/// Validate every percent escape before passing a segment to the UTF-8 decoder.
fn decode(part: &str) -> Option<&str> {
    if part.is_empty() {
        return None;
    }
    for (i, b) in part.bytes().enumerate() {
        if b == b'%'
            && !part
                .as_bytes()
                .get(i + 1..i + 3)
                .is_some_and(|pair| pair.iter().all(u8::is_ascii_hexdigit))
        {
            return None;
        }
    }
    Some(part)
}

/// Normalize one segment at a time, rejecting decoded separators and traversal above the root.
fn local(from: &str, raw: &str) -> Option<String> {
    let mut parts: Vec<String> = if raw.starts_with('/') {
        Vec::new()
    } else {
        from.rsplit_once('/')
            .map_or_else(Vec::new, |(p, _)| p.split('/').map(str::to_owned).collect())
    };
    for part in raw
        .strip_prefix('/')
        .unwrap_or(raw)
        .trim_end_matches('/')
        .split('/')
    {
        let decoded = percent_decode_str(decode(part)?).decode_utf8().ok()?;
        if decoded.contains(['/', '\\']) || decoded.chars().any(char::is_control) {
            return None;
        }
        match decoded.as_ref() {
            "." => {}
            ".." => {
                parts.pop()?;
            }
            _ => parts.push(decoded.into_owned()),
        }
    }
    Some(parts.join("/"))
}

/// Resolve a path within one alias. For legacy fields, `fallback` permits a second
/// lookup from the bundle root when the document-relative target is absent.
pub(super) fn resolve(
    entries: &BTreeSet<(String, String)>,
    alias: &str,
    from: &str,
    raw: &str,
    fallback: bool,
) -> Target {
    if external(raw) {
        return Target::External;
    }
    let path = raw.split('#').next().unwrap_or("");
    if path.is_empty() || path == "/" {
        return Target::External;
    }
    let Some(mut target) = local(from, path) else {
        return Target::Missing;
    };
    let contains = |s: &str| s.is_empty() || entries.contains(&(alias.to_owned(), s.to_owned()));
    if !contains(&target) {
        if fallback
            && !path.starts_with('/')
            && let Some(root) = local("", path)
            && contains(&root)
        {
            target = root;
        } else {
            return Target::Missing;
        }
    }
    Target::Local(target)
}

/// Keep citations useful without forwarding authentication material.
pub(crate) fn sanitize(resource: &str) -> String {
    let resource = resource.split(['?', '#']).next().unwrap_or("");
    if resource.contains('@') || resource.chars().any(char::is_control) {
        return "[redacted]".into();
    }
    resource.into()
}

/// Sanitize each URL in free text and keep the words around it.
/// Text that starts with a URL is sanitized as a whole, because a malformed URL
/// can contain spaces before its credentials.
pub(crate) fn sanitize_text(text: &str) -> String {
    let url = |word: &str| word.contains("://") || word.starts_with("//");
    if text.split_whitespace().next().is_some_and(url) {
        return sanitize(text);
    }
    text.split_inclusive(char::is_whitespace)
        .map(|part| {
            let word = part.trim_end();
            if url(word) {
                sanitize(word) + &part[word.len()..]
            } else {
                part.to_owned()
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use {super::*, proptest::prelude::*};

    #[test]
    fn free_text_keeps_words_around_urls() {
        for (raw, clean) in [
            (
                "See https://wiki.example/x?page=2 for retries.\nNever retry payments.",
                "See https://wiki.example/x for retries.\nNever retry payments.",
            ),
            (
                "Ask ops@example.org, runbook https://user:pass@wiki.example/x today",
                "Ask ops@example.org, runbook [redacted] today",
            ),
            (
                "https://wiki.example/a report?sig=secret",
                "https://wiki.example/a report",
            ),
            ("db://user:pa ss@wiki.example", "[redacted]"),
        ] {
            assert_eq!(sanitize_text(raw), clean);
        }
    }

    proptest! {
        #[test]
        fn resolution_never_escapes(raw in ".{0,180}"){
            if let Some(path)=local("folder/file.md",&raw){
                prop_assert!(!path.starts_with('/'));
                prop_assert!(!path.contains('\\'));
                prop_assert!(!path.split('/').any(|p|p==".."||p=="."));
            }
        }
    }
}
