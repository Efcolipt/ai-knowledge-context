//! Human-readable views of the structured command reports.

use {
    crate::{domain::*, packet::render::safe},
    std::fmt::Write,
};

fn field(v: &Value) -> String {
    v.as_str().map_or_else(|| v.to_string(), str::to_owned)
}

/// Choose a display layout by schema and sanitize terminal control characters.
pub(super) fn report(v: &Value) -> String {
    let mut out = String::new();
    let data = |key: &str| field(&v[key]);
    match v["schema"].as_str() {
        Some("version.v1") => {
            writeln!(
                out,
                "openctx {}\nOKF {} ({})\nRanking {} · wire v{} · features {}",
                data("version"),
                data("okf_version"),
                data("okf_commit"),
                data("ranking"),
                data("wire_version"),
                data("features")
            )
            .unwrap();
        }
        Some("init.v1" | "skill.v1") => {
            let status = if v["planned"] == true {
                "planned"
            } else if v["changed"] == true {
                "changed"
            } else {
                "unchanged"
            };
            writeln!(out, "{} · {status}", data("action")).unwrap();
            for f in v["files"].as_array().into_iter().flatten() {
                writeln!(
                    out,
                    "{}  {}",
                    field(&f["path"]),
                    f["after"].as_str().unwrap_or("")
                )
                .unwrap()
            }
        }
        Some("search.v1") => {
            writeln!(
                out,
                "{} · snapshot {}",
                data("outcome"),
                data("snapshot_id")
            )
            .unwrap();
            for m in v["matches"].as_array().into_iter().flatten() {
                writeln!(
                    out,
                    "{}  {}  {}  [{} · {} · {}]  {}",
                    field(&m["id"]),
                    field(&m["title"]),
                    m["score_micros"],
                    field(&m["status"]),
                    field(&m["trust"]),
                    field(&m["freshness"]),
                    m["reasons"]
                )
                .unwrap();
                for key in ["explain", "redirects"] {
                    if let Some(detail) = m.get(key) {
                        writeln!(out, "  {key} {detail}").unwrap()
                    }
                }
            }
        }
        Some("check.v1") => {
            writeln!(
                out,
                "{} files · {} · snapshot {}",
                data("files_checked"),
                data("counts"),
                data("snapshot_id")
            )
            .unwrap();
            for d in v["findings"].as_array().into_iter().flatten() {
                writeln!(
                    out,
                    "{}:{}:{}  {} {}  {}",
                    field(&d["file"]),
                    d["line"],
                    d["column"],
                    field(&d["severity"]),
                    field(&d["code"]),
                    field(&d["message"])
                )
                .unwrap()
            }
            if let Some(impact) = v.get("impact") {
                out.push_str(&report(impact));
            }
        }
        Some("impact.v1") => {
            writeln!(out, "{}\n{}", data("scope"), data("paths")).unwrap();
            if !v["code_ref"].is_null() {
                writeln!(out, "{}..{}", data("code_base"), data("code_ref")).unwrap()
            }
            for key in ["direct", "indirect", "unresolved"] {
                for item in v[key].as_array().into_iter().flatten() {
                    writeln!(out, "{key}  {item}").unwrap()
                }
            }
        }
        Some("eval.v1") => writeln!(
            out,
            "Gate {}\n{}",
            data("gate"),
            serde_json::to_string_pretty(&v["metrics"]).unwrap()
        )
        .unwrap(),
        _ => out = json_line(v),
    }
    if matches!(v["schema"].as_str(), Some("search.v1" | "impact.v1")) {
        for w in v["warnings"].as_array().into_iter().flatten() {
            writeln!(
                out,
                "warning  {}  {}",
                field(&w["code"]),
                field(&w["message"])
            )
            .unwrap()
        }
    }
    safe(&out)
}
