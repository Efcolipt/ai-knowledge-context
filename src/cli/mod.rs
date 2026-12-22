//! Translate process arguments into application calls and route output to the correct stream.
//!
//! [`pack_args`] combines request input and flags. [`dispatch`] returns a rendered
//! result or a structured error for [`run`] to write.

mod args;
mod text;
use {
    crate::{
        adapters::fs,
        app::{self, Workspace},
        domain::*,
        eval,
        packet::render,
        skill,
    },
    args::*,
    clap::{CommandFactory, Parser},
    std::{
        ffi::OsString,
        io::{self, Write},
        path::{Path, PathBuf},
        process::ExitCode,
        time::Instant,
    },
    time::OffsetDateTime,
};

/// Build the [`clap::Command`] used by [`run`] without parsing any arguments.
///
/// Use it to inspect the available commands or generate help and completions.
///
/// ```
/// let cli = openctx::command();
/// let pack = cli.find_subcommand("pack").unwrap();
/// assert!(pack.get_arguments().any(|arg| arg.get_long() == Some("request")));
/// ```
pub fn command() -> clap::Command {
    Cli::command()
}

/// Resolve a file against the selected working directory and preserve `-` for stdin.
fn read(cwd: &Path, path: PathBuf, limit: usize) -> Result<String> {
    fs::read_input(
        &if path == Path::new("-") {
            path
        } else {
            cwd.join(path)
        },
        limit,
    )
}

/// Apply explicit flags over a request file and reserve stdin for at most one input.
/// The selected output format also governs subsequent error reporting.
fn pack_args(args: Pack, cwd: &Path, report_json: &mut bool) -> Result<Request> {
    let stdin = Some(Path::new("-"));
    if args.request.as_deref() == stdin && args.task_file.as_deref() == stdin {
        return Err(Error::usage("Only one argument may consume stdin."));
    }
    let mut r = match args.request {
        Some(path) => app::decode(&read(cwd, path, MAX_BYTES)?)?,
        None => Request::new(),
    };
    if r.format == Some(Format::Json) {
        *report_json = true
    }
    if let Some(path) = args.task_file {
        r.task = Some(read(cwd, path, TASK_LIMIT).map_err(|e| {
            if e.code == "LIMIT_EXCEEDED" {
                Error::usage("Task exceeds 64 KiB.")
            } else {
                e
            }
        })?);
    } else if args.task.is_some() {
        r.task = args.task;
    }
    args.hints.apply(&mut r);
    if !args.required.is_empty() {
        r.required = args.required;
    }
    r.expect_snapshot = args.expect_snapshot.or(r.expect_snapshot);
    r.max_items = args.max_items.or(r.max_items);
    r.max_bytes = args.max_bytes.or(r.max_bytes);
    r.link_depth = args.link_depth.or(r.link_depth);
    r.budget = args.budget.or(r.budget);
    r.tokenizer = args.tokenizer.or(r.tokenizer);
    Ok(r)
}

/// Rendered output and its measured size for `--stats`.
struct Output {
    bytes: String,
    size: usize,
    unit: &'static str,
}
impl Output {
    /// Measure a non-packet response in bytes, including any trailing newline.
    fn new(bytes: String) -> Self {
        Self {
            size: bytes.len(),
            bytes,
            unit: "bytes",
        }
    }

    /// Serialize a command report for machine consumption or terminal display.
    fn report(value: Value, json: bool) -> Self {
        Self::new(if json {
            json_line(&value)
        } else {
            text::report(&value)
        })
    }
}

/// Validate command-specific inputs and load a workspace only when the command needs one.
fn dispatch(cli: Cli, now: OffsetDateTime, report_json: &mut bool) -> Result<Output> {
    let cwd = std::env::current_dir()
        .map_err(|e| Error::io("Cannot open current directory", e))?
        .join(cli.cwd.unwrap_or_default());
    let cwd = cwd
        .canonicalize()
        .map_err(|e| Error::io("Cannot open -C directory", e))?;
    if !cwd.is_dir() {
        return Err(Error::usage("-C must select a directory."));
    }
    let json = cli.format == Some(Format::Json);
    if cli.format == Some(Format::Md)
        && !matches!(cli.command, Action::Pack(_) | Action::Get { .. })
    {
        return Err(Error::usage(
            "Markdown output is available for pack and get.",
        ));
    }
    if matches!(
        cli.command,
        Action::Init { .. } | Action::Version | Action::Skill { .. }
    ) && (cli.config.is_some() || cli.bundle.is_some() || cli.as_of.is_some())
    {
        return Err(Error::usage(
            "Workspace inputs and --as-of are for knowledge commands.",
        ));
    }
    let project = || fs::discover(&cwd, cli.config.as_deref(), cli.bundle.as_deref());
    let mut request = Request::new();
    request.as_of = cli.as_of.clone();
    let resolve = |p: &fs::Project, r: Request, git: &Git| {
        r.resolve(
            &p.config,
            now,
            app::comparison(p, git.base.as_deref(), git.head.as_deref())?,
        )
    };
    let value = match cli.command {
        Action::Version => {
            let pin = profile();
            let features: Vec<_> = cfg!(feature = "tokenizer")
                .then_some("tokenizer")
                .into_iter()
                .collect();
            json!({"schema":"version.v1","version":env!("CARGO_PKG_VERSION"),"okf_version":pin.version,"okf_commit":pin.commit,"ranking":RANKING,"wire_version":1,"features":features})
        }
        Action::Init { root, dry_run } => fs::init(&cwd, &root, dry_run)?,
        Action::Skill { action } => match action {
            Skill::Print { skill } => {
                if json {
                    return Err(Error::usage("skill print emits raw Markdown only."));
                }
                return Ok(Output::new(skill.text().into()));
            }
            Skill::Install {
                target,
                dry_run,
                replace,
            } => skill::manage(&cwd, target, false, dry_run, replace)?,
            Skill::Check { target } => skill::manage(&cwd, target, true, false, false)?,
        },
        Action::Check { strict, git } => {
            let p = project()?;
            request.task = Some("check".into());
            let req = resolve(&p, request, &git)?;
            Workspace::load(p)?.check(&req, strict)?
        }
        Action::Get {
            id,
            original,
            policy,
        } => {
            let p = project()?;
            request.required.push(id.clone());
            policy.apply(&mut request);
            let req = resolve(&p, request, &Git::default())?;
            let data = Workspace::load(p)?.get(&req, &id, original)?;
            if !json {
                return Ok(Output::new(render::get(&data)));
            }
            data
        }
        Action::Search {
            query,
            limit,
            all_statuses,
            hints,
        } => {
            if limit == 0 {
                return Err(Error::usage("Use a positive search limit."));
            }
            let p = project()?;
            let require_match = hints.require_match;
            request.task = Some(query);
            hints.apply(&mut request);
            request.link_depth = Some(0);
            let req = resolve(&p, request, &Git::default())?;
            Workspace::load(p)?.search(&req, all_statuses, limit, require_match)?
        }
        Action::Pack(mut args) => {
            let git = std::mem::take(&mut args.git);
            let (partial, require_match) = (args.allow_partial, args.hints.require_match);
            let mut r = pack_args(*args, &cwd, report_json)?;
            r.format = cli.format.or(r.format);
            *report_json = r.format == Some(Format::Json);
            r.as_of = cli.as_of.or(r.as_of);
            let p = project()?;
            let req = resolve(&p, r, &git)?;
            req.check_scope()?;
            let delivered = Workspace::load(p)?.deliver(&req, partial, require_match)?;
            return Ok(Output {
                bytes: delivered.bytes,
                size: delivered.size,
                unit: req.budget.unit,
            });
        }
        Action::Impact { paths, git } => {
            if paths.is_empty() && git.base.is_none() {
                return Err(Error::usage("Supply --path or --base."));
            }
            let p = project()?;
            request.task = Some("impact".into());
            request.paths = paths;
            let req = resolve(&p, request, &git)?;
            Workspace::load(p)?.impact(&req)?
        }
        Action::Eval {
            cases,
            strategy,
            compare,
            gate,
        } => {
            if cli.as_of.is_some() {
                return Err(Error::usage("Set as_of inside each evaluation case."));
            }
            let corpus = read(&cwd, cases, 16 << 20)?;
            let ws = Workspace::load(project()?)?;
            ws.complete()?;
            eval::evaluate(&ws.index, &corpus, strategy, compare, gate)?
        }
    };
    Ok(Output::report(value, json))
}

/// Write a diagnostic to stderr and return the error's assigned exit status.
fn fail(error: Error, json: bool) -> ExitCode {
    let data = if json {
        json_line(&error)
    } else {
        let mut data = format!("openctx: {error}\n");
        if let Some(details) = &error.details {
            data.push_str(&text::report(details))
        }
        render::safe(&data)
    };
    let _ = io::stderr().lock().write_all(data.as_bytes());
    ExitCode::from(error.exit)
}

/// Run the CLI with the program name as the first argument.
///
/// Commands use the current working directory and process streams. Results go
/// to stdout and errors to stderr. The caller receives the exit code and
/// decides when to terminate the process. Use [`Workspace::pack`] to receive a
/// packet directly as a string.
///
/// ```no_run
/// fn main() -> std::process::ExitCode {
///     openctx::run(std::env::args_os())
/// }
/// ```
pub fn run(args: impl IntoIterator<Item = OsString>) -> ExitCode {
    let now = OffsetDateTime::now_utc();
    let started = Instant::now();
    let args: Vec<_> = args.into_iter().collect();
    let mut json = args.iter().any(|a| a == "--format=json")
        || args
            .windows(2)
            .any(|p| p[0] == "--format" && p[1] == "json");
    let cli = match Cli::try_parse_from(args) {
        Ok(cli) => cli,
        Err(e) if !e.use_stderr() => {
            let _ = e.print();
            return ExitCode::SUCCESS;
        }
        Err(e) => {
            return fail(
                Error::usage(if json {
                    "Invalid arguments. Run openctx --help or the command's --help.".into()
                } else {
                    e.to_string().trim_end().to_owned()
                }),
                json,
            );
        }
    };
    let stats = cli.stats;
    match dispatch(cli, now, &mut json) {
        Err(error) => fail(error, json),
        Ok(output) => {
            if let Err(e) = io::stdout().lock().write_all(output.bytes.as_bytes()) {
                return fail(Error::io("Cannot write output", e), json);
            }
            if stats {
                let _ = writeln!(
                    io::stderr().lock(),
                    "{} {} · {} bytes · {} µs",
                    output.size,
                    output.unit,
                    output.bytes.len(),
                    started.elapsed().as_micros()
                );
            }
            ExitCode::SUCCESS
        }
    }
}
