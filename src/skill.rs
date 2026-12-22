//! Install or check the embedded agent Skills in the consuming project.

use {
    crate::{adapters::fs, domain::*},
    clap::ValueEnum,
    std::path::Path,
};

/// Skills shipped with this build. Each one works through the openctx executable only.
#[derive(Clone, Copy, ValueEnum)]
pub(crate) enum Guide {
    /// Read project rules for a task.
    Workflow,
    /// Write, retire and validate project rules.
    Author,
}
impl Guide {
    /// Exact Markdown bytes installed by this build and emitted by `skill print`.
    pub fn text(self) -> &'static str {
        match self {
            Self::Workflow => include_str!("../skills/openctx-workflow/SKILL.md"),
            Self::Author => include_str!("../skills/openctx-author/SKILL.md"),
        }
    }

    /// Directory name, which clients expect to equal the Skill name.
    fn name(self) -> &'static str {
        match self {
            Self::Workflow => "openctx-workflow",
            Self::Author => "openctx-author",
        }
    }
}

/// Project-local Skill layout selected by the caller.
#[derive(Clone, Copy, ValueEnum)]
pub(crate) enum Target {
    Agents,
    Claude,
}

/// Select the target paths and delegate drift checks and writes to the filesystem adapter.
pub(crate) fn manage(
    cwd: &Path,
    target: Target,
    check: bool,
    dry: bool,
    replace: bool,
) -> Result<Value> {
    let dir = match target {
        Target::Agents => ".agents",
        Target::Claude => ".claude",
    };
    let files: Vec<_> = Guide::value_variants()
        .iter()
        .map(|g| (format!("{dir}/skills/{}", g.name()), g.text()))
        .collect();
    fs::skill_files(cwd, &files, check, dry, replace)
}
