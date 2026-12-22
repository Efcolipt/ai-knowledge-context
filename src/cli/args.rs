//! Clap definitions shared by argument parsing, generated help and shell completions.
//!
//! Clap uses field and variant documentation as CLI help. Regenerate the command
//! reference when changing user-facing argument descriptions.

use {
    crate::{
        domain::*,
        retrieval::Strategy,
        skill::{Guide, Target},
    },
    clap::{Args, Parser, Subcommand},
    std::path::PathBuf,
};

/// Top-level options shared by the openctx subcommands.
#[derive(Parser)]
#[command(
    name = "openctx",
    version,
    about = "Task-scoped context selection for OKF bundles in Rust",
    disable_help_subcommand = true
)]
pub(super) struct Cli {
    /// Resolve file arguments and discovery from DIR.
    #[arg(short = 'C', global = true, value_name = "DIR")]
    pub cwd: Option<PathBuf>,
    /// Read a specific workspace configuration.
    #[arg(long, global = true, value_name = "FILE", conflicts_with = "bundle")]
    pub config: Option<PathBuf>,
    /// Use a single local OKF root with default settings.
    #[arg(long, global = true, value_name = "DIR")]
    pub bundle: Option<PathBuf>,
    /// Emit JSON, or Markdown for pack and get.
    #[arg(long, global = true, value_enum)]
    pub format: Option<Format>,
    /// Freeze evaluation time at an RFC 3339 instant.
    #[arg(long, global = true, value_name = "INSTANT")]
    pub as_of: Option<String>,
    /// Print elapsed time and measured output size to stderr.
    #[arg(long, global = true)]
    pub stats: bool,
    /// Disable terminal colors.
    #[arg(long, global = true)]
    pub no_color: bool,
    #[command(subcommand)]
    pub command: Action,
}

/// Operations dispatched by the CLI after parsing global options.
#[derive(Subcommand)]
pub(super) enum Action {
    /// Create a workspace config and an empty knowledge directory.
    Init {
        #[arg(long, default_value = "knowledge", value_name = "DIR")]
        root: String,
        #[arg(long)]
        dry_run: bool,
    },
    /// Show binary, ranking, OKF pin and wire versions.
    Version,
    /// Report conformance, quality and policy findings.
    Check {
        /// Fail on warnings as well as errors.
        #[arg(long)]
        strict: bool,
        #[command(flatten)]
        git: Git,
    },
    /// Discover direct matches without graph expansion.
    Search {
        query: String,
        #[arg(long, default_value_t = 10)]
        limit: usize,
        /// Include retired and filtered records in this audit view.
        #[arg(long)]
        all_statuses: bool,
        #[command(flatten)]
        hints: Hints,
    },
    /// Read one qualified ID, following replacements by default.
    Get {
        id: String,
        /// Read the original record for audit.
        #[arg(long)]
        original: bool,
        #[command(flatten)]
        policy: Filter,
    },
    /// Select task evidence and fit the entire response to a budget.
    Pack(Box<Pack>),
    /// Map changed files to affected rules and their inbound links.
    Impact {
        #[arg(long = "path", value_name = "FILE")]
        paths: Vec<String>,
        #[command(flatten)]
        git: Git,
    },
    /// Measure retrieval and delivery on fixed JSONL cases.
    Eval {
        #[arg(long, value_name = "FILE")]
        cases: PathBuf,
        #[arg(long, value_enum, conflicts_with = "compare")]
        strategy: Option<Strategy>,
        #[arg(long)]
        compare: bool,
        #[arg(long)]
        gate: bool,
    },
    /// Manage the optional project-scoped agent Skills.
    Skill {
        #[command(subcommand)]
        action: Skill,
    },
}

/// Inspect or manage the project-local Skill files.
#[derive(Subcommand)]
pub(super) enum Skill {
    /// Print the embedded Markdown exactly.
    Print {
        /// Skill to print.
        #[arg(value_enum, default_value = "workflow")]
        skill: Guide,
    },
    /// Install all Skills in the chosen project directory.
    Install {
        #[arg(long, value_enum)]
        target: Target,
        #[arg(long)]
        dry_run: bool,
        /// Replace modified installations at the owned paths.
        #[arg(long)]
        replace: bool,
    },
    /// Compare installed bytes with this build.
    Check {
        #[arg(long, value_enum)]
        target: Target,
    },
}

/// Optional revisions for adding committed paths to a request.
#[derive(Args, Default)]
pub(super) struct Git {
    /// Add paths changed since the merge base with this local revision.
    #[arg(long, value_name = "REV")]
    pub base: Option<String>,
    /// End revision, defaulting to HEAD.
    #[arg(long, value_name = "REV", requires = "base")]
    pub head: Option<String>,
}

/// Bundle scope and eligibility overrides for knowledge queries.
#[derive(Args)]
pub(super) struct Filter {
    /// Restrict selection to this bundle alias. Repeatable.
    #[arg(long, value_name = "ALIAS")]
    pub only: Vec<String>,
    #[arg(long, value_enum)]
    pub min_trust: Option<Trust>,
    #[arg(long)]
    pub allow_drafts: bool,
    #[arg(long)]
    pub allow_stale: bool,
}
impl Filter {
    /// Overlay explicitly selected CLI filters on the policy from a request file.
    pub fn apply(self, r: &mut Request) {
        if !self.only.is_empty() {
            r.only = self.only;
        }
        r.min_trust = self.min_trust.or(r.min_trust);
        if self.allow_stale {
            r.allow_stale = Some(true);
        }
        if self.allow_drafts {
            r.allow_drafts = Some(true);
        }
    }
}

/// Selection hints and output requirements shared by search and pack.
#[derive(Args)]
pub(super) struct Hints {
    #[command(flatten)]
    pub policy: Filter,
    /// Workspace-relative changed file. Repeatable.
    #[arg(long = "path", value_name = "FILE")]
    pub paths: Vec<String>,
    /// Boost relevant concepts for this role.
    #[arg(long)]
    pub role: Option<String>,
    /// Include scoring signals and matched patterns.
    #[arg(long)]
    pub explain: bool,
    /// Fail when no concepts match.
    #[arg(long)]
    pub require_match: bool,
}
impl Hints {
    /// Replace file-provided paths only when the caller supplied path flags.
    pub fn apply(self, r: &mut Request) {
        self.policy.apply(r);
        if !self.paths.is_empty() {
            r.paths = self.paths;
        }
        r.role = self.role.or(r.role.take());
        if self.explain {
            r.explain = Some(true);
        }
    }
}

/// Inputs for combining a request file with explicit command-line overrides.
#[derive(Args)]
pub(super) struct Pack {
    /// Supply a request.v1 object. Use - for stdin.
    #[arg(long, value_name = "FILE")]
    pub request: Option<PathBuf>,
    #[arg(long, value_name = "TEXT", conflicts_with = "task_file")]
    pub task: Option<String>,
    /// Read up to 64 KiB of UTF-8 task text. Use - for stdin.
    #[arg(long, value_name = "FILE")]
    pub task_file: Option<PathBuf>,
    /// Require a qualified ID and all of its prerequisites. Repeatable.
    #[arg(long = "require", value_name = "ID")]
    pub required: Vec<String>,
    #[arg(long, value_name = "HEX")]
    pub expect_snapshot: Option<String>,
    /// Maximum serialized bytes (512..1048576).
    #[arg(long)]
    pub max_bytes: Option<usize>,
    /// Token limit (128..262144). Requires the tokenizer feature.
    #[arg(long)]
    pub budget: Option<usize>,
    #[arg(long, value_name = "PROFILE")]
    pub tokenizer: Option<String>,
    #[arg(long)]
    pub max_items: Option<usize>,
    /// Use links from matching concepts, 0 or 1. A linked concept that matches
    /// nothing else is added only when it declares the requested role.
    #[arg(long)]
    pub link_depth: Option<u8>,
    /// Skip recoverable conformance errors and mark the packet partial.
    #[arg(long)]
    pub allow_partial: bool,
    #[command(flatten)]
    pub hints: Hints,
    #[command(flatten)]
    pub git: Git,
}
