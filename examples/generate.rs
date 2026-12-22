//! Generate contributor assets in an explicit output directory.
use {
    clap::Command,
    serde_json::{Value, json},
    std::{env, fs, io, path::Path},
};

const ALIAS: &str = "^[a-z][a-z0-9-]{0,31}$";
const HASH: &str = "^[0-9a-f]{64}$";

fn string() -> Value {
    json!({"type":"string"})
}
fn pattern(re: &str) -> Value {
    json!({"type":"string","pattern":re})
}
fn id() -> Value {
    pattern(
        r"^[a-z][a-z0-9-]{0,31}:(?![A-Za-z]:)(?!\.{1,2}(?:/|$))[^/\\\x00-\x1F\x7F]+(?:/(?!\.{1,2}(?:/|$))[^/\\\x00-\x1F\x7F]+)*$",
    )
}
fn number() -> Value {
    json!({"type":"integer","minimum":0})
}
fn bool_schema() -> Value {
    json!({"type":"boolean"})
}
fn time() -> Value {
    json!({"type":"string","format":"date-time"})
}
fn code_ref() -> Value {
    nullable(pattern("^(?:[0-9a-f]{40}|[0-9a-f]{64})$"))
}
fn array(items: Value) -> Value {
    json!({"type":"array","items":items})
}
fn nullable(item: Value) -> Value {
    json!({"anyOf":[item,{"type":"null"}]})
}
fn labels(s: &str) -> Vec<&str> {
    s.split_ascii_whitespace().collect()
}
fn choices(s: &str) -> Value {
    json!({"enum":labels(s)})
}
fn trust() -> Value {
    choices("unverified machine-confirmed human-reviewed")
}
fn fresh() -> Value {
    choices("no_deadline fresh stale malformed")
}
fn reason() -> Value {
    choices("required lexical exact path role trust graph")
}
fn lines() -> Value {
    json!({"type":"array","minItems":2,"maxItems":2,"items":{"type":"integer","minimum":1}})
}
fn object(required: &str, fields: Value, closed: bool) -> Value {
    json!({"type":"object","properties":fields,"required":labels(required),"additionalProperties":!closed})
}
fn schema(name: &str, required: &str, properties: Value, closed: bool) -> Value {
    let mut s = object(&format!("schema {required}"), properties, closed);
    s["properties"]["schema"] = json!({"const":format!("{name}.v1")});
    s
}
fn diagnostic() -> Value {
    object(
        "code message severity",
        json!({"code":string(),"message":string(),"severity":choices("info warning error"),"line":number(),"column":number(),
    "file":string(),"id":id(),"layer":choices("quality conformance policy")}),
        false,
    )
}
fn explanation() -> Value {
    object(
        "terms patterns lexical_micros exact_micros path_micros role_micros trust_micros graph_micros",
        json!({
            "terms":array(string()),"patterns":array(string()),"parents":array(id()),"lexical_micros":number(),"exact_micros":number(),
            "path_micros":number(),"role_micros":number(),"trust_micros":number(),"graph_micros":number()
        }),
        false,
    )
}
fn warnings() -> Value {
    array(object(
        "code message",
        json!({"code":string(),"message":string(),"id":id()}),
        false,
    ))
}
fn request() -> Value {
    let mut s = schema(
        "request",
        "",
        json!({
            "task":{"type":"string","maxLength":65536},"paths":array(string()),"required":array(id()),"only":array(pattern(ALIAS)),"as_of":time(),"role":pattern(ALIAS),
            "allow_stale":bool_schema(),"allow_drafts":bool_schema(),"min_trust":trust(),"link_depth":{"enum":[0,1]},"format":choices("md json"),
            "expect_snapshot":pattern(HASH),"explain":bool_schema(),
            "max_bytes":{"type":"integer","minimum":512,"maximum":1048576},"max_items":{"type":"integer","minimum":1,"maximum":64},
            "budget":{"type":"integer","minimum":128,"maximum":262144},"tokenizer":{"const":"cl100k_base"}
        }),
        true,
    );
    s["anyOf"] = json!([
        {"required":["task"],"properties":{"task":{"pattern":r"\S"}}},
        {"required":["paths"],"properties":{"paths":{"minItems":1}}},
        {"required":["required"],"properties":{"required":{"minItems":1}}}
    ]);
    s["dependentRequired"] = json!({"budget":["tokenizer"],"tokenizer":["budget"]});
    s["not"] = json!({"required":["budget","max_bytes"]});
    s
}
fn packet() -> Value {
    let item = object(
        "id type title file sha256 lines status trust freshness attestation sources required excerpt text score_micros reasons",
        json!({
            "id":id(),"type":string(),"title":string(),"file":string(),"sha256":pattern(HASH),"lines":nullable(lines()),
            "status":choices("stable draft"),"trust":trust(),"freshness":fresh(),"attestation":choices("not_applicable not_run"),
            "sources":array(object("resource",json!({"resource":string(),"id":string()}),false)),"required":bool_schema(),"excerpt":bool_schema(),
            "text":string(),"score_micros":number(),"reasons":array(reason()),"explain":explanation(),"redirects":array(id()),"stale_after":{}
        }),
        false,
    );
    schema(
        "packet",
        "outcome snapshot_id code_ref as_of ranking role policy budget items omitted warnings",
        json!({
            "outcome":choices("ok partial empty"),"snapshot_id":pattern(HASH),"code_ref":code_ref(),"code_base":code_ref(),"as_of":time(),"ranking":string(),
            "role":nullable(pattern(ALIAS)),"policy":object("allow_stale allow_drafts min_trust",json!({"allow_stale":bool_schema(),"allow_drafts":bool_schema(),"min_trust":trust()}),false),
            "budget":object("unit limit",json!({"unit":choices("bytes tokens"),"tokenizer":string(),"limit":number()}),false),
            "items":array(item),"omitted":{"type":"object","additionalProperties":number()},
            "omitted_samples":array(object("id reason",json!({"id":id(),"reason":string()}),false)),
            "warnings":warnings()
        }),
        false,
    )
}
fn impact() -> Value {
    let affected = object(
        "id file owner status",
        json!({"id":id(),"owner":nullable(string()),"file":string(),"status":string(),"references":array(id()),"patterns":array(string())}),
        false,
    );
    schema(
        "impact",
        "snapshot_id code_base code_ref paths direct indirect unresolved",
        json!({"snapshot_id":pattern(HASH),"code_base":code_ref(),"code_ref":code_ref(),
    "paths":array(string()),"direct":array(affected.clone()),"indirect":array(affected),"unresolved":array(string()),"warnings":warnings()}),
        false,
    )
}
fn assets() -> Vec<(&'static str, Value)> {
    let mut schemas = vec![
        ("request", request()),
        ("packet", packet()),
        ("impact", impact()),
        (
            "version",
            schema(
                "version",
                "version okf_version okf_commit ranking wire_version features",
                json!({"version":string(),"okf_version":string(),"okf_commit":pattern("^[0-9a-f]{40}$"),"ranking":string(),"wire_version":{"const":1},"features":array(string())}),
                false,
            ),
        ),
        (
            "error",
            schema(
                "error",
                "code message exit",
                json!({"code":string(),"message":string(),"exit":{"type":"integer","minimum":1,"maximum":7},"details":{"type":"object"}}),
                false,
            ),
        ),
        (
            "handoff",
            schema(
                "handoff",
                "task_id goal role snapshot_id as_of code_ref required write_scope acceptance",
                json!({"task_id":string(),"goal":string(),"role":pattern(ALIAS),"snapshot_id":pattern(HASH),"as_of":time(),"code_ref":code_ref(),"required":array(id()),"write_scope":array(string()),"acceptance":array(string())}),
                true,
            ),
        ),
        (
            "result",
            schema(
                "result",
                "task_id snapshot_id code_ref status findings evidence changes tests open_questions proposed_knowledge",
                json!({"task_id":string(),"snapshot_id":pattern(HASH),"code_ref":code_ref(),"status":choices("done blocked conflict"),"findings":array(string()),
        "evidence":array(object("id lines",json!({"id":id(),"lines":nullable(lines())}),true)),"changes":array(string()),"tests":array(string()),"open_questions":array(string()),"proposed_knowledge":array(string())}),
                true,
            ),
        ),
        (
            "eval-case",
            schema(
                "eval-case",
                "id as_of request relevant must_include forbidden outcome",
                json!({"id":{"type":"string","minLength":1},"as_of":time(),"request":request(),"relevant":array(id()),"must_include":array(id()),"forbidden":array(id()),"outcome":choices("ok empty partial REQUIRED_UNAVAILABLE BUDGET_TOO_SMALL SNAPSHOT_MISMATCH NO_MATCH")}),
                true,
            ),
        ),
        (
            "eval",
            schema(
                "eval",
                "snapshot_id strategies metrics cases gate",
                json!({"snapshot_id":pattern(HASH),"strategies":array(choices("full lexical")),"metrics":{"type":"object"},"cases":array(object("id expected slice results",json!({"id":string(),"expected":string(),"slice":choices("task_text path_only required_only"),"results":{"type":"object"}}),false)),
        "gate":object("enforced passed failures regressions",json!({"enforced":bool_schema(),"passed":bool_schema(),"failures":array(string()),"regressions":array(string())}),false)}),
                false,
            ),
        ),
        (
            "get",
            schema(
                "get",
                "snapshot_id as_of id file sha256 metadata body warnings",
                json!({"snapshot_id":pattern(HASH),"as_of":time(),"id":id(),"file":string(),"sha256":pattern(HASH),"metadata":{"type":"object"},"body":string(),"warnings":array(diagnostic()),"redirects":array(id()),"links":array(id())}),
                false,
            ),
        ),
        (
            "search",
            schema(
                "search",
                "snapshot_id as_of outcome matches",
                json!({"snapshot_id":pattern(HASH),"as_of":time(),"outcome":choices("ok empty"),
        "matches":array(object("id title status trust freshness score_micros reasons",json!({"id":id(),"title":string(),"status":string(),"trust":trust(),"freshness":fresh(),"score_micros":number(),"reasons":array(reason()),"explain":explanation(),"redirects":array(id())}),false)),"warnings":warnings()}),
                false,
            ),
        ),
        (
            "check",
            schema(
                "check",
                "snapshot_id files_checked counts findings",
                json!({"snapshot_id":pattern(HASH),"files_checked":number(),
        "counts":object("errors warnings info concepts",json!({"errors":number(),"warnings":number(),"info":number(),"concepts":number()}),false),"findings":array(diagnostic()),"impact":impact()}),
                false,
            ),
        ),
    ];
    for name in ["skill", "init"] {
        schemas.push((name,schema(name,"action planned changed files",json!({"action":choices("init install check"),"planned":bool_schema(),"changed":bool_schema(),
            "files":array(object("path",json!({"path":string(),"before":nullable(pattern(HASH)),"after":pattern(HASH)}),false))}),false)));
    }
    schemas
}
fn reference(cmd: &mut Command, doc: &mut String, prefix: &str) {
    let name = format!("{prefix}{}", cmd.get_name());
    doc.push_str(&format!(
        "## `{name}`\n\n```text\n{}\n```\n\n",
        cmd.render_long_help()
            .to_string()
            .trim_end()
            .lines()
            .map(str::trim_end)
            .collect::<Vec<_>>()
            .join("\n")
    ));
    for sub in cmd.get_subcommands_mut() {
        reference(sub, doc, &format!("{name} "))
    }
}
fn main() -> io::Result<()> {
    let dir = env::args_os().nth(1).expect("supply an output directory");
    let dir = Path::new(&dir);
    for sub in ["schemas/v1", "docs", "completions"] {
        fs::create_dir_all(dir.join(sub))?;
    }
    for (name, mut doc) in assets() {
        doc["$schema"] = json!("https://json-schema.org/draft/2020-12/schema");
        doc["title"] = json!(format!("openctx {name}.v1"));
        fs::write(
            dir.join(format!("schemas/v1/{name}.v1.json")),
            format!("{}\n", serde_json::to_string_pretty(&doc)?),
        )?;
    }
    let mut command = openctx::command();
    command.build();
    let mut doc =
        "# Command reference\n\nGenerated from the Rust argument definitions.\n\n".to_string();
    reference(&mut command, &mut doc, "");
    fs::write(dir.join("docs/cli.md"), format!("{}\n", doc.trim_end()))?;
    use clap_complete::Shell;
    for shell in [Shell::Bash, Shell::Fish, Shell::Zsh, Shell::PowerShell] {
        clap_complete::generate_to(
            shell,
            &mut openctx::command(),
            "openctx",
            dir.join("completions"),
        )?;
    }
    Ok(())
}
