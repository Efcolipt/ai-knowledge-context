use {super::*, std::process::Command as Git};

fn git(cwd: &Path, args: &[&str]) -> String {
    let out = Git::new("git")
        .current_dir(cwd)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .args([
            "-c",
            "user.name=Fixture",
            "-c",
            "user.email=test@example.org",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.hooksPath=off",
            "-c",
            "core.autocrlf=false",
        ])
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap().trim().into()
}
fn commit(cwd: &Path, message: &str) {
    git(cwd, &["add", "--all"]);
    git(cwd, &["commit", "--quiet", "-m", message]);
}
#[test]
fn impact_covers_requirements_and_malformed_rules() {
    let dir = project();
    let cwd = dir.path();
    rule(cwd, "base", "", "Base");
    rule(cwd, "needs", "x-openctx-requires: [/base.md]\n", "Needs");
    rule(
        cwd,
        "both",
        "x-openctx-requires: [/base.md]\n",
        "[base](base.md)",
    );
    let v = ok(cwd, &["impact", "--path", "knowledge/base.md"]);
    let indirect: Vec<_> = v["indirect"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| (i["id"].as_str().unwrap(), i["references"].clone()))
        .collect();
    assert_eq!(
        indirect,
        [
            ("local:both", json!(["local:base"])),
            ("local:needs", json!(["local:base"]))
        ]
    );
    assert_eq!(v["warnings"], json!([]));
    write(cwd, "knowledge/broken.md", "---\ntype: [abc\n---\n");
    let v = ok(cwd, &["impact", "--path", "knowledge/broken.md"]);
    assert_eq!(v["unresolved"], json!(["knowledge/broken.md"]));
    assert_eq!(v["warnings"][0]["code"], "INCOMPLETE_SCAN");
    let v = ok(cwd, &["search", "needs"]);
    assert_eq!(v["warnings"][0]["code"], "INCOMPLETE_SCAN");
    let e = response(cwd, &["get", "local:broken"], 4);
    assert!(e["message"].as_str().unwrap().contains("malformed"));
}
#[test]
fn comparison_starts_at_the_merge_base() {
    if Git::new("git").arg("--version").output().is_err() {
        return;
    }
    let dir = project();
    let cwd = dir.path();
    rule(cwd, "topic", "x-openctx-paths: [src/topic/**]\n", "Topic");
    rule(cwd, "other", "x-openctx-paths: [src/other/**]\n", "Other");
    git(cwd, &["init", "-q", "-b", "trunk"]);
    commit(cwd, "Initial");
    git(cwd, &["checkout", "-q", "-b", "topic"]);
    write(cwd, "src/topic/a.rs", "file");
    commit(cwd, "Topic");
    git(cwd, &["checkout", "-q", "trunk"]);
    write(cwd, "src/other/b.rs", "file");
    commit(cwd, "Other");
    let v = ok(cwd, &["impact", "--base", "trunk", "--head", "topic"]);
    assert_eq!(v["paths"], json!(["src/topic/a.rs"]));
    assert_eq!(v["code_base"], git(cwd, &["rev-parse", "trunk"]));
    let p = ok(cwd, &["pack", "--base", "trunk", "--head", "topic"]);
    assert_eq!(ids(&p), ["local:topic"]);
}
#[test]
fn impact_is_one_reverse_hop_and_git_is_explicit() {
    let dir = project();
    let cwd = dir.path();
    rule(
        cwd,
        "primary",
        "x-openctx-owner: payments\nx-openctx-paths: [src/**]\n",
        "Details",
    );
    rule(cwd, "other", "", "[link](primary.md)");
    rule(cwd, "far", "", "[link](other.md)");
    rule(cwd, "gone", "", "Removed");
    write(cwd, "src/old name.rs", "file");
    let v = ok(cwd, &["impact", "--path", "src/test.rs"]);
    assert!(v["code_ref"].is_null());
    assert_eq!(v["indirect"].as_array().unwrap().len(), 1);
    assert_eq!(v["indirect"][0]["id"], "local:other");
    assert_eq!(v["direct"][0]["owner"], "payments");
    response(cwd, &["impact", "--base", "HEAD"], 3);
    if Git::new("git").arg("--version").output().is_err() {
        return;
    }
    git(cwd, &["init", "-q"]);
    commit(cwd, "Initial");
    let base = git(cwd, &["rev-parse", "HEAD"]);
    fs::rename(cwd.join("src/old name.rs"), cwd.join("src/new name.rs")).unwrap();
    fs::remove_file(cwd.join("knowledge/gone.md")).unwrap();
    write(cwd, "-flag", "file");
    commit(cwd, "Move");
    write(cwd, "src/untracked.rs", "untracked");
    write(cwd, "src/new name.rs", "unstaged");
    let v = ok(cwd, &["impact", "--base", "HEAD~1", "--path", "extra.txt"]);
    assert_eq!(v["code_base"], base);
    assert_eq!(v["code_ref"], git(cwd, &["rev-parse", "HEAD"]));
    assert_eq!(
        v["paths"],
        json!([
            "-flag",
            "extra.txt",
            "knowledge/gone.md",
            "src/new name.rs",
            "src/old name.rs"
        ])
    );
    assert_eq!(v["unresolved"], json!(["knowledge/gone.md"]));
    let p = ok(cwd, &["pack", "--base", &base]);
    assert_eq!(p["code_base"], base);
    assert_eq!(ids(&p), ["local:primary"]);
    let check = ok(cwd, &["check", "--base", &base, "--head", "HEAD"]);
    assert_eq!(check["impact"]["direct"], v["direct"]);
    for rev in ["--help", "HEAD;echo", "$(pwd)", "HEAD..HEAD", "HEAD\n"] {
        response(cwd, &["impact", &format!("--base={rev}")], 2);
    }
    #[cfg(unix)]
    {
        write(cwd, "src/new\nline.rs", "newline");
        commit(cwd, "Control character");
        response(cwd, &["impact", "--base", "HEAD~1"], 2);
    }
}
