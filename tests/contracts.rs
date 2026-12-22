use {
    assert_cmd::{Command, cargo::cargo_bin},
    serde_json::{Value, json},
    std::{collections::BTreeMap, fs, path::Path},
};

fn validators() -> BTreeMap<String, jsonschema::Validator> {
    let mut schemas = BTreeMap::new();
    for file in fs::read_dir("schemas/v1").unwrap() {
        let path = file.unwrap().path();
        let schema: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        let validator = jsonschema::validator_for(&schema).unwrap();
        schemas.insert(
            path.file_stem().unwrap().to_str().unwrap().to_owned(),
            validator,
        );
    }
    assert_eq!(schemas.len(), 14);
    schemas
}

#[test]
fn all_published_objects_are_valid() {
    let schemas = validators();
    let check = |value: &Value| {
        let name = value["schema"].as_str().unwrap();
        if let Err(e) = schemas[name].validate(value) {
            panic!("{name} error at {}: {e}", e.instance_path())
        }
    };
    let base = Path::new("examples/delivery");
    for name in ["handoff", "request", "packet", "result"] {
        let mut v: Value =
            serde_json::from_slice(&fs::read(base.join(format!("{name}.v1.json"))).unwrap())
                .unwrap();
        check(&v);
        v["unexpected"] = json!(true);
        assert_eq!(
            schemas[&format!("{name}.v1")].is_valid(&v),
            name == "packet"
        );
    }
    for path in [
        "examples/delivery/cases.jsonl",
        "fixtures/eval/development.jsonl",
        "fixtures/eval/held-out.jsonl",
    ] {
        for line in fs::read_to_string(path).unwrap().lines() {
            check(&serde_json::from_str(line).unwrap());
        }
    }
    for args in [
        vec!["version"],
        vec!["pack", "--task", "retry", "--explain"],
        vec!["get", "local:rules/retry"],
        vec!["check"],
        vec!["search", "audit", "--explain"],
        vec!["impact", "--path", "src/delivery/send.rs"],
        vec!["eval", "--cases", "cases.jsonl", "--compare"],
        vec!["skill", "install", "--target", "claude", "--dry-run"],
    ] {
        let mut c = Command::new(cargo_bin!("openctx"));
        c.current_dir(base).args(args).args(["--format", "json"]);
        let a = c.assert().success();
        check(&serde_json::from_slice(&a.get_output().stdout).unwrap());
    }
    let dir = tempfile::tempdir().unwrap();
    let mut c = Command::new(cargo_bin!("openctx"));
    c.current_dir(dir.path()).args(["init", "--format", "json"]);
    let a = c.assert().success();
    check(&serde_json::from_slice(&a.get_output().stdout).unwrap());
    let a = Command::new(cargo_bin!("openctx"))
        .args(["--format=json", "unknown"])
        .assert()
        .code(2);
    check(&serde_json::from_slice(&a.get_output().stderr).unwrap());
    assert!(!schemas["request.v1"].is_valid(&json!({"schema":"request.v1","role":"qa"})));
    for bad in [
        "local:../demo",
        "local:bad//id",
        "local:/abs",
        "local:foo/../bar",
        "local:foo\\bar",
        "local:bad\nname",
    ] {
        assert!(
            !schemas["request.v1"].is_valid(&json!({"schema":"request.v1","required":[bad]})),
            "{bad}"
        );
    }
}

#[test]
fn skill_frontmatter_and_cli_stay_aligned() {
    use saphyr_parser::{Event, Parser};
    let mut cmd = openctx::command();
    cmd.build();
    for (name, text) in [
        (
            "openctx-workflow",
            include_str!("../skills/openctx-workflow/SKILL.md"),
        ),
        (
            "openctx-author",
            include_str!("../skills/openctx-author/SKILL.md"),
        ),
    ] {
        let (meta, guide) = text
            .strip_prefix("---\n")
            .unwrap()
            .split_once("\n---\n")
            .unwrap();
        let tokens = Parser::new_from_str(meta)
            .map(|event| event.unwrap().0)
            .filter_map(|event| {
                if let Event::Scalar(v, ..) = event {
                    Some(v.into_owned())
                } else {
                    None
                }
            })
            .collect::<Vec<_>>();
        assert_eq!(tokens[0..3], ["name", name, "description"]);
        assert!(!tokens[3].is_empty() && tokens[3].len() < 1024);
        for arg in guide.split_whitespace().filter(|s| s.starts_with("--")) {
            // The frontmatter fence of an example is not a flag.
            let flag = arg.trim_matches(|c: char| !c.is_alphabetic());
            if flag.is_empty() {
                continue;
            }
            assert!(
                cmd.get_subcommands()
                    .flat_map(|c| c.get_arguments())
                    .any(|a| a.get_long() == Some(flag)),
                "{flag}"
            );
        }
    }
    cmd.debug_assert();
}
