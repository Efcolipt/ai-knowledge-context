use super::*;

#[test]
fn reserved_and_recoverable_errors() {
    let root = project();
    let cwd = root.path();
    rule(cwd, "good", "", "Evidence");
    for (name, raw) in [
        ("other", "no type"),
        ("missing", "---\nname: text\n---\n"),
        (
            "sub/index",
            "---\ntype: Rule\n---\n# Index\n* [X](/good.md)\n",
        ),
        ("index", "# Heading\n* missing link\n"),
        ("log", "## 2024-01-01\n* A\n## 2025-01-01\n* B\n"),
        ("sub/log", "## 2026-02-29\n* X\n"),
        ("broken", "---\ntype: [abc\n---\n"),
        ("unterminated", "---\ntype: Rule\n"),
        ("array", "---\n[one,two]\n---\n"),
        ("duplicate", "---\ntype: Rule\ntype: Rule\n---\n"),
    ] {
        write(cwd, &format!("knowledge/{name}.md"), raw)
    }
    let check = response(cwd, &["check"], 5);
    assert_eq!(check["details"]["counts"]["errors"], 8, "{check}");
    assert_eq!(check["details"]["counts"]["warnings"], 2);
    for f in check["details"]["findings"].as_array().unwrap() {
        assert!(f["line"].as_u64().unwrap() >= 1);
        assert!(f["file"].as_str().unwrap().starts_with("knowledge/"));
    }
    response(cwd, &["pack", "--task", "good"], 5);
    let p = ok(cwd, &["pack", "--task", "good", "--allow-partial"]);
    assert_eq!(p["outcome"], "partial");
    assert_eq!(ids(&p), ["local:good"]);
    response(
        cwd,
        &["pack", "--require", "local:broken", "--allow-partial"],
        4,
    );
    response(cwd, &["get", "local:index", "--original"], 4);
}
#[test]
fn minimal_core_yaml_bom_crlf_and_unknown_values() {
    let root = project();
    let cwd = root.path();
    write(
        cwd,
        "knowledge/v.md",
        "\u{feff}---\r\ntype: Custom\r\ntags: yes, no\r\nsources: {resource: 'all purchase orders', id: purchase}\r\nparameters: {name: x, type: date}\r\nx-new: {nested: yes, c: null}\r\n---\r\nHéllo\r\nline two\r\n",
    );
    write(cwd, "knowledge/bare.md", "---\ntype: Rule\n---\n");
    write(cwd, "knowledge/spec.MD", "---\n!! invalid");
    write(cwd, "knowledge/.hidden/bad.md", "---\ninvalid");
    let v = ok(cwd, &["get", "local:v"]);
    assert_eq!(v["body"], "Héllo\r\nline two");
    assert_eq!(v["metadata"]["tags"], json!(["yes, no"]));
    assert_eq!(v["metadata"]["x-new"]["nested"], "yes");
    assert!(v["metadata"]["sources"].is_array());
    assert!(v["metadata"]["parameters"].is_array());
    assert_eq!(v["warnings"][0]["code"], "UTF8_BOM");
    let p = ok(cwd, &["pack", "--task", "héllo"]);
    assert_eq!(p["items"][0]["lines"], json!([8, 9]));
    assert_eq!(p["items"][0]["sources"][0]["id"], "purchase");
    let p = ok(cwd, &["pack", "--require", "local:bare"]);
    assert!(p["items"][0]["lines"].is_null());
    assert_eq!(p["items"][0]["text"], "");
    assert_eq!(ok(cwd, &["check"])["files_checked"], 2);
    response(cwd, &["check", "--strict"], 5);
}
#[test]
fn trust_and_deadline_boundaries() {
    let root = project();
    let cwd = root.path();
    for (id, fields, trust, fresh) in [
        (
            "human",
            "generated: {by: bot, at: '2026-12-01T03:00:00+03:00'}\nverified: {by: 'human:eva', at: 2026-12-01}\nstale_after: 2026-12-01\n",
            "human-reviewed",
            "stale",
        ),
        (
            "old",
            "generated: {by: 'human:eva', at: 2026-12-01}\nverified: {by: 'human:eva', at: '2026-11-30T23:59:59Z'}\n",
            "unverified",
            "no_deadline",
        ),
        (
            "bot",
            "verified: [{by: 'process:qa', at: 2026-11-30}, {by: 'human:x'}]\nstale_after: '2026-12-01T00:00:01Z'\n",
            "machine-confirmed",
            "fresh",
        ),
        (
            "malformed",
            "generated: {by: bot, at: invalid}\nverified: {by: 'human:eva', at: 2026-12-01}\nstale_after: 2026-02-30\n",
            "unverified",
            "malformed",
        ),
        (
            "empty",
            "status: []\nstale_after: null\nverified: []\n",
            "unverified",
            "no_deadline",
        ),
    ] {
        rule(cwd, id, fields, "Content");
        let v = ok(
            cwd,
            &[
                "get",
                &format!("local:{id}"),
                "--original",
                "--as-of",
                CLOCK,
            ],
        );
        assert_eq!(v["metadata"]["trust"], trust);
        assert_eq!(v["metadata"]["freshness"], fresh);
    }
    let e = response(cwd, &["get", "local:malformed"], 4);
    assert_eq!(e["message"], "Cannot read local:malformed (stale).");
    let v = ok(
        cwd,
        &[
            "pack",
            "--task",
            "content",
            "--as-of",
            CLOCK,
            "--allow-stale",
            "--min-trust",
            "human-reviewed",
        ],
    );
    assert_eq!(ids(&v), ["local:human"]);
    assert_eq!(v["policy"]["allow_stale"], true);
    assert_eq!(v["items"][0]["stale_after"], "2026-12-01");
}
#[test]
fn links_and_version_fallback() {
    let root = project();
    let cwd = root.path();
    for id in [
        "a b",
        "other",
        "s/third",
        "ignored",
        "asset",
        "root",
        "s/local",
        #[cfg(not(windows))]
        "other:part",
    ] {
        rule(cwd, id, "", "Content");
    }
    write(
        cwd,
        "knowledge/s/source.md",
        "---\ntype: Attested Computation\nresource: root.md\nexecutor: {resource: local.md}\nattester: {resource: /asset.md}\nruntime: python\nsources: [{resource: all rows in production},{resource: 'https://user:pass@example.org/file?secret=x'}]\n---\n[ref][foo] [root](/other.md#ref) [three](third.md) [missing](none.md) [url](file:///etc/passwd)\n\n[bad](..%2fignored.md) [bad](%zz.md) [bad](%00.md) [bad](../../ignored.md)\n\n![picture](/ignored.md) [[ignored]]\n\n```\n[not](/ignored.md)\n```\n\n[foo]: ../a%20b.md\n",
    );
    let v = ok(cwd, &["get", "local:s/source"]);
    assert_eq!(
        v["links"],
        json!([
            "local:a b",
            "local:asset",
            "local:other",
            "local:root",
            "local:s/local",
            "local:s/third"
        ])
    );
    assert_eq!(v["metadata"]["attestation"], "not_run");
    assert!(!v.to_string().contains("pass@"));
    assert_eq!(v["warnings"].as_array().unwrap().len(), 5);
    write(
        cwd,
        "knowledge/index.md",
        "---\nokf_version: '0.3'\n---\n# Contents\n* [Root](root.md) - Root rule\n",
    );
    let v = ok(cwd, &["get", "local:s/source"]);
    assert!(
        !v["links"]
            .as_array()
            .unwrap()
            .contains(&json!("local:root"))
    );
    assert_eq!(v["warnings"].as_array().unwrap().len(), 6);
    #[cfg(not(windows))]
    ok(cwd, &["get", "local:other:part"]);
}
#[test]
fn yaml_expansion_limits_are_hard_errors() {
    let root = project();
    let cwd = root.path();
    for input in [
        format!("x: {}{}", "[".repeat(35), "]".repeat(35)),
        format!("v: &v a\nx: [{}]", "*v, ".repeat(1100)),
        format!("x: [{}]", "1, ".repeat(10000)),
        format!("a: &a [{}]\nx: [{}]", "1,".repeat(1000), "*a,".repeat(30)),
    ] {
        rule(cwd, "blocked", &format!("{input}\n"), "");
        assert_eq!(
            response(cwd, &["pack", "--task", "x", "--allow-partial"], 5)["code"],
            "LIMIT_EXCEEDED"
        );
    }
}
