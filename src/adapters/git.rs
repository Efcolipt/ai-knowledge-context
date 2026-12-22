//! Convert a local commit comparison into path hints for a workspace.
//!
//! Git supplies only changed filenames. The knowledge snapshot always comes
//! from the local filesystem, even when comparing two historical revisions.

use {
    crate::domain::*,
    std::{
        collections::BTreeSet,
        io::Read,
        path::Path,
        process::{Command, Stdio},
        time::{Duration, Instant},
    },
    wait_timeout::ChildExt,
};

/// Per-subprocess byte ceiling, independent of the number of paths in a diff.
const MAX_STDOUT: u64 = 8 * 1024 * 1024;
/// Report a Git failure without relaying repository-controlled diagnostics.
fn unavailable() -> Error {
    Error::new(
        3,
        "GIT_UNAVAILABLE",
        "Cannot compare local commits. Check the repository, Git installation, local references and history depth.",
    )
}

/// Run one Git subprocess under the shared deadline with bounded stdout and prompts disabled.
fn execute(root: &Path, deadline: Instant, args: &[&str]) -> Result<Vec<u8>> {
    let mut command = Command::new("git");
    command.current_dir(root).env_clear();
    for key in ["PATH", "SystemRoot", "WINDIR", "TEMP", "TMP"] {
        if let Some(value) = std::env::var_os(key) {
            command.env(key, value);
        }
    }
    let null = if cfg!(windows) { "NUL" } else { "/dev/null" };
    command
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", null)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_NO_LAZY_FETCH", "1")
        .env("GIT_ALLOW_PROTOCOL", "")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_NO_REPLACE_OBJECTS", "1")
        .args([
            "--no-pager",
            "-c",
            "core.fsmonitor=false",
            "-c",
            &format!("core.hooksPath={null}"),
            "-c",
            "log.showSignature=false",
        ])
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped());
    let mut child = command.spawn().map_err(|_| unavailable())?;
    let stdout = child.stdout.take().ok_or_else(unavailable)?;
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let data = stdout
            .take(MAX_STDOUT + 1)
            .read_to_end(&mut bytes)
            .map(|_| bytes);
        let _ = tx.send(data);
    });
    let outcome = (|| {
        let left = || {
            deadline
                .checked_duration_since(Instant::now())
                .ok_or_else(unavailable)
        };
        let data = rx
            .recv_timeout(left()?)
            .map_err(|_| unavailable())?
            .map_err(|_| unavailable())?;
        if data.len() > MAX_STDOUT as usize {
            return Err(Error::limit("Git output exceeds 8 MiB."));
        }
        let status = child
            .wait_timeout(left()?)
            .map_err(|_| unavailable())?
            .ok_or_else(unavailable)?;
        if !status.success() {
            return Err(unavailable());
        }
        Ok(data)
    })();
    if outcome.is_err() {
        let _ = child.kill();
        let _ = child.wait();
    }
    outcome
}

/// Limit revision arguments to simple names and ancestry expressions before invoking Git.
fn validate(rev: &str) -> Result<()> {
    if rev.is_empty()
        || rev.len() > 1024
        || rev.starts_with('-')
        || rev.contains("..")
        || !rev
            .chars()
            .all(|c| c.is_alphanumeric() || "_./-~^".contains(c))
    {
        return Err(Error::usage(
            "Use a local commit ID, branch or simple revision such as HEAD~1.",
        ));
    }
    Ok(())
}

/// Resolve both revisions to commits, then collect sorted paths under the workspace.
/// The diff starts at their merge base, so later commits on the base branch are left out.
/// The NUL-delimited diff preserves spaces. Disabling rename detection keeps both paths.
pub(crate) fn compare(root: &Path, base: &str, head: &str) -> Result<Comparison> {
    validate(base)?;
    validate(head)?;
    let deadline = Instant::now() + Duration::from_secs(15);
    let line = |args: &[&str]| -> Result<String> {
        let out = String::from_utf8(execute(root, deadline, args)?).map_err(|_| unavailable())?;
        let text = out
            .strip_suffix('\n')
            .ok_or_else(unavailable)?
            .trim_end_matches('\r');
        if text.chars().any(char::is_control) {
            return Err(unavailable());
        }
        Ok(text.to_owned())
    };
    let top = line(&["rev-parse", "--show-toplevel"])?;
    let top = Path::new(&top).canonicalize().map_err(|_| unavailable())?;
    let workspace = root.canonicalize().map_err(|_| unavailable())?;
    let prefix = workspace.strip_prefix(top).map_err(|_| unavailable())?;
    let resolve = |rev: &str| -> Result<String> {
        let id = line(&[
            "rev-parse",
            "--verify",
            "--end-of-options",
            &format!("{rev}^{{commit}}"),
        ])?;
        if !matches!(id.len(), 40 | 64) || !id.bytes().all(|c| c.is_ascii_hexdigit()) {
            return Err(unavailable());
        }
        Ok(id)
    };
    let base = resolve(base)?;
    let head = resolve(head)?;
    let output = execute(
        root,
        deadline,
        &[
            "diff",
            "--name-only",
            "-z",
            "--no-renames",
            "--no-ext-diff",
            "--no-textconv",
            "--ignore-submodules=all",
            &format!("{base}...{head}"),
            "--",
        ],
    )?;
    if !output.is_empty() && !output.ends_with(&[0]) {
        return Err(unavailable());
    }
    let mut paths = BTreeSet::new();
    for (n, raw) in output
        .split(|&b| b == 0)
        .filter(|s| !s.is_empty())
        .enumerate()
    {
        if n >= 10_000 {
            return Err(Error::limit("Git diff exceeds 10,000 paths."));
        }
        let raw =
            std::str::from_utf8(raw).map_err(|_| Error::usage("Git filenames must be UTF-8."))?;
        if !relative(raw) {
            return Err(Error::usage(
                "Git filename contains unsupported control characters or path components.",
            ));
        }
        let Ok(path) = Path::new(raw).strip_prefix(prefix) else {
            continue;
        };
        paths.insert(code_path(path.to_str().ok_or_else(Error::outside)?)?);
    }
    Ok(Comparison {
        base,
        head,
        paths: paths.into_iter().collect(),
    })
}
