//! Project discovery and bounded file access through directory handles.
//!
//! After opening the starting directory, descend into each bundle one
//! component at a time. Both the scanner and writers use these checks.

mod snapshot;
mod write;
use {
    crate::domain::*,
    cap_fs_ext::{DirExt, FollowSymlinks, OpenOptionsFollowExt},
    cap_std::{
        ambient_authority,
        fs::{Dir, Metadata, OpenOptions},
    },
    std::{
        io::{self, Read},
        path::{Path, PathBuf},
    },
};
pub(crate) use {
    snapshot::scan,
    write::{init, skill_files},
};

/// The directory anchoring relative paths and its validated configuration.
pub(crate) struct Project {
    pub root: PathBuf,
    pub config: Config,
}

/// Open a starting directory selected by the caller or configuration discovery.
fn ambient(path: &Path) -> Result<Dir> {
    Dir::open_ambient_dir(path, ambient_authority())
        .map_err(|e| Error::io("Cannot open workspace", e))
}

/// Inspect an entry without following links. Only a missing entry yields `None`.
fn metadata(parent: &Dir, name: &str) -> Result<Option<Metadata>> {
    match parent.symlink_metadata(name) {
        Ok(m) => Ok(Some(m)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(Error::io("Cannot inspect workspace entry", e)),
    }
}

/// Recognize symbolic links and Windows reparse points before opening an entry.
fn linked(meta: &Metadata) -> bool {
    #[cfg(windows)]
    {
        use cap_fs_ext::OsMetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return true;
        }
    }
    meta.file_type().is_symlink()
}

/// Descend from `parent` without following links, optionally creating missing directories.
fn directory(parent: &Dir, path: &str, create: bool) -> Result<Dir> {
    let mut dir = parent
        .try_clone()
        .map_err(|e| Error::io("Cannot open workspace", e))?;
    if path == "." {
        return Ok(dir);
    }
    if !relative(path) {
        return Err(Error::outside());
    }
    for name in path.split('/') {
        match metadata(&dir, name)? {
            Some(m) if linked(&m) => return Err(Error::outside()),
            None if create => dir
                .create_dir(name)
                .map_err(|e| Error::io("Cannot create project directory", e))?,
            _ => {}
        }
        dir = dir.open_dir_nofollow(name).map_err(|e| {
            Error::io(
                "Cannot open required directory. Check the configured root",
                e,
            )
        })?;
    }
    Ok(dir)
}

/// Open a regular file and check the handle before reading its contents.
fn open(parent: &Dir, name: &str) -> Result<cap_std::fs::File> {
    let mut opts = OpenOptions::new();
    opts.read(true).follow(FollowSymlinks::No);
    let file = parent
        .open_with(name, &opts)
        .map_err(|e| Error::io("Cannot read project file", e))?;
    let m = file
        .metadata()
        .map_err(|e| Error::io("Cannot inspect project file", e))?;
    if !m.is_file() || linked(&m) {
        return Err(Error::outside());
    }
    Ok(file)
}

/// Read one byte past the limit to distinguish overflow from an exact fit.
fn bounded(reader: impl Read, max: usize) -> Result<Vec<u8>> {
    let mut data = Vec::new();
    reader
        .take(max as u64 + 1)
        .read_to_end(&mut data)
        .map_err(|e| Error::io("Cannot read input", e))?;
    if data.len() > max {
        return Err(Error::limit(format!("Input exceeds {max} bytes.")));
    }
    Ok(data)
}

/// Read bounded UTF-8 input from a file, or from stdin when `path` is `-`.
pub(crate) fn read_input(path: &Path, max: usize) -> Result<String> {
    let bytes = if path == Path::new("-") {
        bounded(io::stdin().lock(), max)?
    } else {
        let (dir, name) = parent_name(path)?;
        let dir = ambient(dir)?;
        if let Some(m) = metadata(&dir, name)?
            && (linked(&m) || !m.is_file())
        {
            return Err(Error::outside());
        }
        bounded(open(&dir, name)?, max)?
    };
    String::from_utf8(bytes).map_err(|_| Error::usage("Supply a UTF-8 input file."))
}

/// Separate the file name from its parent, using the current directory for bare names.
fn parent_name(path: &Path) -> Result<(&Path, &str)> {
    let name = path
        .file_name()
        .and_then(|v| v.to_str())
        .ok_or_else(Error::outside)?;
    let dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    Ok((dir, name))
}

/// Resolve a bundle override, explicit configuration or nearest ancestor configuration.
/// Automatic discovery checks the directory containing `.git` before stopping.
pub(crate) fn discover(
    cwd: &Path,
    explicit: Option<&Path>,
    bundle: Option<&Path>,
) -> Result<Project> {
    if let Some(bundle) = bundle {
        let abs = cwd.join(bundle);
        let (dir, root) = if let Ok(rel) = abs.strip_prefix(cwd)
            && !rel
                .components()
                .any(|c| matches!(c, std::path::Component::ParentDir))
        {
            let s = rel
                .to_str()
                .ok_or_else(Error::outside)?
                .replace(std::path::MAIN_SEPARATOR, "/");
            (
                cwd,
                if s.is_empty() {
                    ".".into()
                } else {
                    normalize_root(&s)?
                },
            )
        } else {
            let (dir, name) = parent_name(&abs)?;
            (dir, normalize_root(name)?)
        };
        return Ok(Project {
            root: dir.to_owned(),
            config: Config::single(root),
        });
    }
    let file = if let Some(path) = explicit {
        cwd.join(path)
    } else {
        let mut found = None;
        for dir in cwd.ancestors() {
            let here = ambient(dir)?;
            if metadata(&here, "openctx.toml")?.is_some() {
                found = Some(dir.join("openctx.toml"));
                break;
            }
            if metadata(&here, ".git")?.is_some() {
                break;
            }
        }
        found.ok_or_else(|| {
            Error::config("No openctx.toml found. Run openctx init or pass --bundle DIR.")
        })?
    };
    let (parent, _) = parent_name(&file)?;
    let config = Config::parse(&read_input(&file, MAX_BYTES)?)?;
    Ok(Project {
        root: parent.to_owned(),
        config,
    })
}
