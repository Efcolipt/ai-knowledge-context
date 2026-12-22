# Maintaining the OKF pin

An ordinary Cargo build uses only [okf.lock.toml](okf.lock.toml). The reviewed repository is a contributor-only submodule. A missing submodule never triggers a build-time fetch. Verify the configured origin before initializing a checkout.

```sh
git submodule update --init --checkout -- upstream/okf
python3 compat/check.py
```

The check compares the staged Git tree entry, origin, checked-out commit and SHA-256 digests of five raw Git blobs. In clean CI the staged tree equals the reviewed commit.

The comparison below additionally needs Linux x86_64, Bubblewrap with user namespaces enabled, CPython 3.13.7 and the pinned PyYAML wheel.

```sh
cargo build --release --locked
python3 -m venv target/compat
target/compat/bin/pip install --only-binary=:all: --require-hashes -r compat/requirements.txt
target/compat/bin/python compat/check.py --compare target/release/openctx
```

The comparison executes verified helper bytes over copies of synthetic fixtures in a separate mount and network namespace with a cleared environment. Review upstream scripts before approving changes. Results compare IDs, lifecycle, current trust, freshness and redirects at 2026-12-01T00:00:00Z. Human diagnostic wording and machine paths are excluded. The initial result matched all 29 concepts across delivery, ledger, stock and privacy. The strict delivery validator checked three files with zero errors and warnings.

## Upgrade procedure

1. Open a focused pull request from a proposed commit or the weekly submodule update. Keep automatic merging disabled. Compare the old and new SPEC.md, helper scripts, Skills, examples and license. Never use a moving remote head during builds.
2. In an isolated checkout detach the submodule at the reviewed candidate commit. Update the gitlink, supported version, hash manifest and explicit file allowlist together. Review any missing, renamed or new upstream files before changing the allowlist.
3. Map each normative change to Rust behavior and regression fixtures. Run the same corpus and clock on both revisions. Record disagreements in [divergences.toml](divergences.toml) with the specification section, fixture, rationale and linked issue. The specification governs interpretation. Keep additional selection policy separate.
4. Review the pin check, isolated comparison, old and new evaluation reports, package contents and release impact together. Update THIRD_PARTY.md and the changelog. Revert the complete pin and implementation change if necessary.
