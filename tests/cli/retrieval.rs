use super::*;

#[test]
fn filters_do_not_change_bm25_and_reasons_are_ordered() {
    let root = project();
    let cwd = root.path();
    rule(cwd, "bravo", "x-openctx-roles: [backend]\n", "value");
    rule(cwd, "alpha", "", "value");
    let search = || ok(cwd, &["search", "value", "--explain", "--as-of", CLOCK]);
    let first = search();
    assert_eq!(first["matches"][0]["id"], "local:alpha");
    rule(cwd, "draft", "status: draft\n", "value value value");
    rule(cwd, "wrong", "status: unknown\n", "value");
    rule(cwd, "old", "stale_after: 2026-01-01\n", "value");
    assert_eq!(first["matches"], search()["matches"]);
    let all = ok(
        cwd,
        &["search", "value", "--all-statuses", "--as-of", CLOCK],
    );
    assert_eq!(all["matches"].as_array().unwrap().len(), 5);
    let p = ok(
        cwd,
        &[
            "pack",
            "--task",
            "value",
            "--role",
            "backend",
            "--as-of",
            CLOCK,
            "--explain",
        ],
    );
    assert_eq!(ids(&p), ["local:bravo", "local:alpha"]);
    assert_eq!(p["items"][0]["reasons"], json!(["lexical", "role"]));
    assert_eq!(p["outcome"], "partial");
    assert_eq!(
        p["omitted"],
        json!({"draft":1,"stale":1,"unknown_status":1})
    );
    assert!(!p.to_string().contains("local:draft"));
    assert_eq!(
        ok(cwd, &["pack", "--task", "zzz", "--role", "backend"])["outcome"],
        "empty"
    );
    for cmd in [
        &["pack", "--task", "zzz", "--require-match"][..],
        &["search", "zzz", "--require-match"][..],
    ] {
        assert_eq!(response(cwd, cmd, 4)["code"], "NO_MATCH")
    }
}
#[test]
fn no_markup_metadata_or_alias_hits() {
    let dir = project();
    let cwd = dir.path();
    rule(
        cwd,
        "one",
        "title: Azimuth\ntags: [spark]\nverified: {by: 'human:zelda', at: 2026-01-01}\n",
        "Use myKeyWithDigits2. [label](https://host.example.org/uniqueurl) `inline`\n\n<div>hiddenword</div>\n\n```rust\nvisibleword\n```",
    );
    for q in [
        "local",
        "zelda",
        "uniqueurl",
        "hiddenword",
        "verified",
        "2026",
        "rust",
        "example",
    ] {
        assert_eq!(ok(cwd, &["search", q])["outcome"], "empty", "{q}");
    }
    for q in [
        "key",
        "digits2",
        "inline",
        "visibleword",
        "ＳＰＡＲＫ",
        "azimuth",
        "label",
    ] {
        assert_eq!(
            ok(cwd, &["search", q])["matches"][0]["id"],
            "local:one",
            "{q}"
        );
    }
    let score = |q| ok(cwd, &["search", q])["matches"][0]["score_micros"].clone();
    assert_eq!(score("key digits2"), score("digits2 key key"));
}
#[test]
fn redirects_are_bounded_and_keep_originals_for_audit() {
    let dir = project();
    let cwd = dir.path();
    for i in 0..9 {
        rule(
            cwd,
            &format!("old{i}"),
            &format!("status: deprecated\nsuperseded_by: old{}.md\n", i + 1),
            "Historic secret",
        );
    }
    rule(cwd, "old9", "", "Current evidence");
    let g = ok(cwd, &["get", "local:old1"]);
    assert_eq!(g["redirects"].as_array().unwrap().len(), 8);
    assert_eq!(g["id"], "local:old9");
    response(cwd, &["get", "local:old0"], 4);
    let p = ok(
        cwd,
        &["pack", "--task", "local:old1", "--require", "local:old1"],
    );
    assert_eq!(ids(&p), ["local:old9"]);
    assert!(p["items"][0]["required"].as_bool().unwrap());
    assert_eq!(p["items"][0]["redirects"][0], "local:old1");
    assert!(!p.to_string().contains("secret"));
    assert_eq!(ok(cwd, &["pack", "--task", "Historic"])["outcome"], "empty");
    assert_eq!(
        ok(cwd, &["get", "local:old0", "--original"])["body"],
        "Historic secret"
    );
    rule(cwd, "old9", "status: draft\n", "Draft evidence");
    response(cwd, &["pack", "--require", "local:old1"], 4);
    rule(
        cwd,
        "old9",
        "status: deprecated\nsuperseded_by: old8.md\n",
        "Retired",
    );
    response(cwd, &["pack", "--require", "local:old8"], 4);
}
#[test]
fn graph_is_one_hop_and_requirements_are_atomic() {
    let dir = project();
    let cwd = dir.path();
    for id in ["one", "two"] {
        rule(
            cwd,
            id,
            "x-openctx-requires: [/shared.md]\n",
            "keyword [go](extra.md)",
        )
    }
    rule(cwd, "shared", "", "Invariant");
    rule(cwd, "extra", "x-openctx-roles: [qa]\n", "[go](another.md)");
    rule(cwd, "another", "x-openctx-roles: [qa]\n", "[go](extra.md)");
    let p = ok(
        cwd,
        &["pack", "--task", "keyword", "--role", "qa", "--explain"],
    );
    assert_eq!(
        ids(&p),
        ["local:one", "local:shared", "local:two", "local:extra"]
    );
    assert_eq!(p["items"][1]["required"], true);
    assert_eq!(p["items"][3]["score_micros"], 750000);
    assert_eq!(
        p["items"][3]["explain"]["parents"],
        json!(["local:one", "local:two"])
    );
    let p = ok(
        cwd,
        &[
            "pack",
            "--task",
            "keyword",
            "--role",
            "qa",
            "--link-depth",
            "0",
            "--max-items",
            "2",
        ],
    );
    assert_eq!(ids(&p), ["local:one", "local:shared"]);
    assert_eq!(p["omitted"]["item_limit"], 1);
    let q = ok(
        cwd,
        &[
            "pack",
            "--require",
            "local:two",
            "--require",
            "local:one",
            "--require",
            "local:two",
        ],
    );
    assert_eq!(ids(&q), ["local:one", "local:shared", "local:two"]);
    assert!(
        q["items"]
            .as_array()
            .unwrap()
            .iter()
            .all(|i| i["required"] == true)
    );
    response(
        cwd,
        &["pack", "--require", "local:one", "--max-items", "1"],
        4,
    );
    rule(cwd, "shared", "x-openctx-requires: [/two.md]\n", "Cycle");
    assert_eq!(
        response(cwd, &["pack", "--require", "local:one"], 4)["code"],
        "REQUIRED_UNAVAILABLE"
    );
    rule(cwd, "third", "", "keyword");
    let p = ok(cwd, &["pack", "--task", "keyword"]);
    assert_eq!(ids(&p), ["local:third"]);
    assert_eq!(p["omitted"]["requirement_cycle"], 2);
    rule(cwd, "bad", "x-openctx-requires: other:shared\n", "current");
    response(
        cwd,
        &["pack", "--require", "local:bad", "--allow-partial"],
        4,
    );
}
#[test]
fn required_closure_has_a_hard_limit() {
    let dir = project();
    let cwd = dir.path();
    for i in 0..33 {
        let fields = if i < 32 {
            format!("x-openctx-requires: [/{}.md]\n", i + 1)
        } else {
            String::new()
        };
        rule(cwd, &i.to_string(), &fields, "Rule");
    }
    let q = |id, exit| {
        response(
            cwd,
            &[
                "pack",
                "--require",
                id,
                "--max-items",
                "64",
                "--max-bytes",
                "65536",
            ],
            exit,
        )
    };
    assert_eq!(ids(&q("local:1", 0)).len(), 32);
    assert_eq!(q("local:0", 4)["code"], "REQUIRED_UNAVAILABLE");
}
#[test]
fn exact_byte_boundary_and_atomic_excerpts() {
    let dir = project();
    let cwd = dir.path();
    rule(
        cwd,
        "big",
        "",
        &format!(
            "# Topic\n\nImportant café.\n\n# Else\n\n{}",
            "oversized ".repeat(480)
        ),
    );
    let pack = |size: &str, exit| {
        response(
            cwd,
            &[
                "pack",
                "--require",
                "local:big",
                "--as-of",
                CLOCK,
                "--max-bytes",
                size,
            ],
            exit,
        )
    };
    let full = pack("9999", 0);
    let exact = full.to_string().len() + 1;
    assert!((1000..10000).contains(&exact));
    let p = pack(&exact.to_string(), 0);
    assert_eq!(p.to_string().len() + 1, exact);
    assert_eq!(
        pack(&(exact - 1).to_string(), 4)["code"],
        "BUDGET_TOO_SMALL"
    );
    let partial = ok(
        cwd,
        &[
            "pack",
            "--task",
            "café",
            "--max-bytes",
            "1024",
            "--as-of",
            CLOCK,
        ],
    );
    assert_eq!(partial["items"][0]["excerpt"], true);
    assert_eq!(partial["items"][0]["lines"], json!([4, 6]));
    assert_eq!(partial["items"][0]["text"], "# Topic\n\nImportant café.");
    assert_eq!(partial["outcome"], "partial");
    for content in [
        format!("- First\n- Listing {}", "tail ".repeat(500)),
        format!("```txt\nListing {}\n```", "tail ".repeat(500)),
        format!("| H |\n|---|\n| Listing {} |", "tail ".repeat(500)),
    ] {
        rule(cwd, "block", "", &content);
        assert_eq!(
            response(
                cwd,
                &["pack", "--task", "listing", "--max-bytes", "1024"],
                4
            )["code"],
            "BUDGET_TOO_SMALL"
        );
    }
}
#[test]
fn excerpts_prefer_rare_terms_over_common_ones() {
    let dir = project();
    let cwd = dir.path();
    for id in ["first", "second"] {
        rule(cwd, id, "", "Wrong names in fields");
    }
    rule(
        cwd,
        "card",
        "",
        &format!(
            "# Background\n\nThe names of fields were wrong.\n\n# Must\n\nNever charge a card twice.\n\n# Rest\n\n{}",
            "oversized ".repeat(480)
        ),
    );
    let p = ok(
        cwd,
        &[
            "pack",
            "--task",
            "names of fields are wrong when I charge a card",
            "--max-bytes",
            "1200",
            "--max-items",
            "1",
            "--as-of",
            CLOCK,
        ],
    );
    assert_eq!(ids(&p), ["local:card"]);
    assert_eq!(
        p["items"][0]["text"],
        "# Must\n\nNever charge a card twice."
    );
}
#[test]
fn sentences_match_topics_and_plurals_only() {
    let dir = project();
    let cwd = dir.path();
    rule(cwd, "refund", "", "Return the funds within a week.");
    rule(cwd, "storage", "", "Keep the logs for a month.");
    let find = |task| ok(cwd, &["pack", "--task", task, "--explain"]);
    let p = find("Add a test for the refunds");
    assert_eq!(ids(&p), ["local:refund"]);
    assert_eq!(p["items"][0]["explain"]["terms"], json!(["refunds"]));
    rule(cwd, "short", "", "Keep it short.");
    for task in ["Make the turbine report its speed", "the", "logging"] {
        assert_eq!(find(task)["outcome"], "empty", "{task}");
    }
}
#[test]
fn a_path_match_outranks_any_text_match() {
    let dir = project();
    let cwd = dir.path();
    rule(
        cwd,
        "text",
        "",
        "charge card invoice ledger receipt currency",
    );
    rule(cwd, "zone", "x-openctx-paths: [src/**]\n", "Unrelated");
    let p = ok(
        cwd,
        &[
            "pack",
            "--task",
            "charge card invoice ledger receipt currency",
            "--path",
            "src/pay.rs",
        ],
    );
    assert_eq!(ids(&p), ["local:zone", "local:text"]);
    let score = |i: usize| p["items"][i]["score_micros"].as_u64().unwrap();
    assert!(score(0) < score(1));
    rule(cwd, "named", "", "Named, named and named again.");
    let p = ok(
        cwd,
        &[
            "pack",
            "--task",
            "local:named",
            "--path",
            "src/pay.rs",
            "--max-items",
            "1",
        ],
    );
    assert_eq!(ids(&p), ["local:named"]);
}
#[test]
fn a_retired_title_leads_to_the_replacement() {
    let dir = project();
    let cwd = dir.path();
    rule(
        cwd,
        "old",
        "title: Payout schedule\nstatus: deprecated\nsuperseded_by: new.md\n",
        "Settle weekly.",
    );
    rule(cwd, "new", "title: Settlement\n", "Settle daily.");
    let p = ok(cwd, &["pack", "--task", "payout schedule"]);
    assert_eq!(ids(&p), ["local:new"]);
    assert_eq!(p["items"][0]["redirects"], json!(["local:old"]));
    assert_eq!(ok(cwd, &["pack", "--task", "weekly"])["outcome"], "empty");
    fs::remove_file(cwd.join("knowledge/new.md")).unwrap();
    let p = ok(cwd, &["pack", "--task", "payout schedule"]);
    assert_eq!(p["outcome"], "empty");
    assert_eq!(p["omitted"], json!({"missing_replacement":1}));
}
#[test]
fn excerpt_cannot_satisfy_another_groups_requirement() {
    let dir = project();
    let cwd = dir.path();
    rule(
        cwd,
        "shared",
        "x-openctx-paths: [src/**]\n",
        &format!("Match\n\n{}", "large ".repeat(700)),
    );
    rule(cwd, "later", "x-openctx-requires: [/shared.md]\n", "Match");
    let p = ok(
        cwd,
        &[
            "pack",
            "--task",
            "match",
            "--max-bytes",
            "1900",
            "--path",
            "src/test.rs",
        ],
    );
    assert_eq!(ids(&p), ["local:shared"]);
    assert_eq!(p["items"][0]["excerpt"], true);
    assert_eq!(p["omitted"]["budget"], 1);
}
#[test]
fn snapshot_includes_all_visible_markdown_but_only_requested_evidence() {
    let root = project();
    let cwd = root.path();
    write(
        cwd,
        "openctx.toml",
        "schema=1\n[[bundles]]\nalias='local'\nroot='knowledge'\n[[bundles]]\nalias='extra'\nroot='other'\n",
    );
    rule(cwd, "one", "", "apple");
    write(cwd, "other/two.md", "---\ntype: Extension\n---\napple");
    let get = || {
        ok(
            cwd,
            &[
                "pack",
                "--task",
                "apple",
                "--only",
                "local",
                "--as-of",
                CLOCK,
                "--explain",
            ],
        )
    };
    let p = get();
    assert_eq!(ids(&p), ["local:one"]);
    assert!(!p.to_string().contains("extra:"));
    rule(cwd, ".hidden", "", "secret");
    write(cwd, "other/image.png", "different");
    assert_eq!(p, get());
    write(cwd, "other/two.md", "---\ntype: Other\n---\napple");
    let q = get();
    assert_ne!(p["snapshot_id"], q["snapshot_id"]);
    assert_eq!(p["items"], q["items"]);
    rule(cwd, "one", "", "apple changed");
    assert_ne!(q["snapshot_id"], get()["snapshot_id"]);
    assert_eq!(
        response(
            cwd,
            &[
                "pack",
                "--task",
                "apple",
                "--expect-snapshot",
                q["snapshot_id"].as_str().unwrap(),
                "--stats"
            ],
            6
        )["code"],
        "SNAPSHOT_MISMATCH"
    );
    response(
        cwd,
        &["pack", "--only", "local", "--require", "extra:two"],
        4,
    );
}
#[test]
fn tokenizer_golden() {
    let dir = project();
    let cwd = dir.path();
    rule(cwd, "unicode", "", "café ☕ <|endoftext|> 🔬");
    let args = [
        "pack",
        "--require",
        "local:unicode",
        "--as-of",
        CLOCK,
        "--budget",
        "512",
        "--tokenizer",
        "cl100k_base",
    ];
    #[cfg(not(feature = "tokenizer"))]
    assert_eq!(response(cwd, &args, 2)["code"], "TOKENIZER_UNAVAILABLE");
    #[cfg(feature = "tokenizer")]
    {
        let v = ok(cwd, &args);
        let bpe = tiktoken_rs::cl100k_base_singleton();
        let size = bpe.encode_ordinary(&format!("{v}\n")).len();
        assert_eq!(v["items"][0]["text"], "café ☕ <|endoftext|> 🔬");
        assert!((129..512).contains(&size));
        let n = size.to_string();
        let mut exact = args;
        exact[6] = &n;
        let v = ok(cwd, &exact);
        assert_eq!(bpe.encode_ordinary(&format!("{v}\n")).len(), size);
        let smaller = (size - 1).to_string();
        exact[6] = &smaller;
        assert_eq!(response(cwd, &exact, 4)["code"], "BUDGET_TOO_SMALL");
    }
}

#[test]
fn reserve_the_summary_before_dropping_the_last_optional_group() {
    let root = project();
    let cwd = root.path();
    rule(
        cwd,
        "large",
        "x-openctx-paths: [src/**]\n",
        &"oversized ".repeat(100),
    );
    let query = |budget: &str| {
        ok(
            cwd,
            &[
                "pack",
                "--path",
                "src/review",
                "--as-of",
                CLOCK,
                "--max-bytes",
                budget,
                "--max-items",
                "1",
            ],
        )
    };
    let exact = query("5000").to_string().len() + 1;
    rule(cwd, "small", "x-openctx-paths: [src/**]\n", "Short rule");
    let p = query(&exact.to_string());
    assert_eq!(ids(&p), ["local:small"]);
    assert_eq!(p["omitted"]["budget"], 1);
    assert!(p.to_string().len() < exact);
}

#[test]
fn out_of_scope_requirement_fails_before_accessing_missing_root() {
    let root = project();
    let cwd = root.path();
    write(
        cwd,
        "openctx.toml",
        "schema=1\n[[bundles]]\nalias='local'\nroot='knowledge'\n[[bundles]]\nalias='extra'\nroot='missing'\n",
    );
    let e = response(
        cwd,
        &["pack", "--only", "local", "--require", "extra:unavailable"],
        4,
    );
    assert_eq!(e["code"], "REQUIRED_UNAVAILABLE");
    assert!(!e.to_string().contains("extra:unavailable"));
    response(cwd, &["pack", "--only", "local", "--task", "hello"], 3);
}
