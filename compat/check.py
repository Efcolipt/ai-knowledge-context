"""Verify the reviewed Git objects and optionally compare isolated helpers."""

import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import tomllib

ROOT = Path(__file__).resolve().parents[1]
UPSTREAM = ROOT / "upstream/okf"
ORIGIN = "https://github.com/open-knowledge-format/open-knowledge-format.git"
TIME = "2026-12-01T00:00:00Z"
VALIDATOR = "skills/okf-generate/scripts/validate.py"
SCANNER = "skills/okf-consume/scripts/scan.py"
REQUIRED = {
    "SPEC.md", "skills/okf-generate/SKILL.md", "skills/okf-consume/SKILL.md",
    VALIDATOR, SCANNER,
}


def require(ok, message):
    if not ok:
        raise SystemExit(message)


def git(repo, *args):
    return subprocess.check_output(["git", "-C", repo, *args], timeout=10)


def verify():
    pin = tomllib.loads((ROOT / "compat/okf.lock.toml").read_text())
    rev = pin["commit"]
    require(pin["version"] == "0.3", "Review profile before upgrading")
    require(set(pin["sha256"]) == REQUIRED, "Unexpected manifest entries")
    for key, value in [("url", ORIGIN), ("path", "upstream/okf")]:
        actual = git(ROOT, "config", "-f", ".gitmodules", "--get",
                     f"submodule.upstream/okf.{key}").decode().strip()
        require(actual == value, f"Unexpected submodule {key}")
    entry = git(ROOT, "ls-files", "-s", "--", "upstream/okf").decode().split()
    require(entry == ["160000", rev, "0", "upstream/okf"], "Gitlink differs from manifest")
    require(git(UPSTREAM, "remote", "get-url", "origin").decode().strip() == ORIGIN,
            "Unexpected checked out origin")
    require(git(UPSTREAM, "rev-parse", "HEAD").decode().strip() == rev, "Wrong checkout")
    blobs = {}
    for path, digest in pin["sha256"].items():
        raw = git(UPSTREAM, "cat-file", "blob", f"{rev}:{path}")
        require(hashlib.sha256(raw).hexdigest() == digest, f"Digest mismatch for {path}")
        blobs[path] = raw
    print(f"OKF {pin['version']} at {rev} verified against five raw Git blobs")
    return blobs


def compare(blobs, binary, temp):
    require(sys.version_info[:3] == (3, 13, 7) and sys.prefix != sys.base_prefix,
            "Run with the pinned CPython 3.13.7 virtual environment")
    import yaml
    require(yaml.__version__ == "6.0.3", "Install the hashed comparison dependencies")
    # Only verified helper bytes and synthetic fixture copies enter the sandbox.
    for name in [VALIDATOR, SCANNER]:
        (temp / Path(name).name).write_bytes(blobs[name])
    sandbox = ["bwrap", "--unshare-all", "--die-with-parent", "--clearenv",
               "--ro-bind", "/usr", "/usr", "--proc", "/proc", "--dev", "/dev",
               "--tmpfs", "/tmp", "--setenv", "PATH", "/usr/bin"]
    for path in ["/lib", "/lib64", sys.base_prefix]:
        if Path(path).exists() and not path.startswith("/usr"):
            sandbox.extend(["--ro-bind", path, path])
    sandbox.extend(["--ro-bind", sys.prefix, "/venv", "--ro-bind", str(temp), "/test",
                    "--setenv", "LD_LIBRARY_PATH", f"{sys.base_prefix}/lib",
                    "/venv/bin/python", "-I", "-B"])
    for fixture in ["examples/delivery/knowledge", "fixtures/eval/ledger",
                    "fixtures/eval/stock", "fixtures/eval/privacy"]:
        source = ROOT / fixture
        for md in source.rglob("*.md"):
            require(not md.is_symlink() and md.resolve().is_relative_to(source.resolve()),
                    "Unexpected fixture symlink")
            copy = temp / fixture / md.relative_to(source)
            copy.parent.mkdir(parents=True, exist_ok=True)
            copy.write_bytes(md.read_bytes())

        def upstream(script, *args):
            result = subprocess.check_output(
                [*sandbox, f"/test/{Path(script).name}", f"/test/{fixture}",
                 "--json", "--now", TIME, *args], timeout=30)
            return json.loads(result)

        def rust(*args):
            result = subprocess.check_output(
                [binary, "--bundle", temp / fixture, "--as-of", TIME,
                 "--format", "json", *args], timeout=15)
            return json.loads(result)

        report = rust("check")
        scan = upstream(SCANNER)
        if fixture.startswith("examples/"):
            ref = upstream(VALIDATOR, "--strict")
            require(report["files_checked"] == ref["files_checked"] == 3, "Bad file count")
            for key in ["errors", "warnings"]:
                require(report["counts"][key] == ref[key] == 0, f"Unexpected {key}")
            require(scan["summary"]["trust"]["unverified"] == 2, "Wrong trust counts")
            require(scan["summary"]["stale"] == 0, "Wrong stale count")
        require(report["counts"]["concepts"] == len(scan["concepts"]), "Concept count mismatch")
        for concept in scan["concepts"]:
            name = "local:" + concept["id"]
            original = rust("get", name, "--original")
            require(original["id"] == name, f"ID mismatch for {name}")
            meta = original["metadata"]
            for key in ["status", "trust"]:
                require(meta[key] == concept[key], f"{key} mismatch for {name}")
            stale = meta["freshness"] in ("stale", "malformed")
            require(stale == concept["stale"], f"Freshness mismatch for {name}")
            if concept["replacement_id"]:
                current = rust("get", name)
                require(current["id"] == "local:" + concept["replacement_id"],
                        f"Replacement mismatch for {name}")
        print(f"{fixture} matched {len(scan['concepts'])} reference concepts")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--compare", type=Path, metavar="OPENCTX")
    args = parser.parse_args()
    reviewed = verify()
    if args.compare:
        with tempfile.TemporaryDirectory() as directory:
            compare(reviewed, args.compare.resolve(), Path(directory))
