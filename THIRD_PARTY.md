# Provenance and third-party material

The Rust implementation, evaluation corpus and tooling are first-party. The project brief supplied the technical specification, the synthetic delivery example, the initial workflow and the expected packet. The checked-in specification preserves that revision. The packet golden file uses compact sorted JSON with a final LF.

## Open Knowledge Format

The contributor submodule at `upstream/okf` references [open-knowledge-format/open-knowledge-format](https://github.com/open-knowledge-format/open-knowledge-format/tree/dfef2d1572aba0f9a1b7d305f6cf02836b62cce1), revision `dfef2d1572aba0f9a1b7d305f6cf02836b62cce1`, under [Apache-2.0](https://github.com/open-knowledge-format/open-knowledge-format/blob/dfef2d1572aba0f9a1b7d305f6cf02836b62cce1/LICENSE.md). The reference specification, Skills and helpers are unmodified. Upstream files stay outside the Cargo archive. The packaged manifest records a revision and file hashes only.

## Dependencies

Cargo.lock identifies the resolved crates, versions, registry and checksums. Inspect `cargo tree --locked --all-features` and `cargo metadata --locked --all-features --format-version 1` for the graph and license expressions. The optional tokenizer uses the cl100k_base data distributed by tiktoken-rs. The contributor-only comparison environment uses PyYAML 6.0.3 under MIT. Dependency licenses and notices remain with the corresponding distributions. Review and include required license files when distributing compiled binaries.

The projects listed in section 2 of the design brief informed the design. No code, fixtures, or documentation from their implementations were incorporated.
