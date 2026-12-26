# OpenRustyGB agent entry point

Before changing migration code, device drivers, UI, packaging, or releases,
read [`GROK_BUILD_TRANSFER_BRIEF.md`](GROK_BUILD_TRANSFER_BRIEF.md) and
[`docs/PROJECT_CONTEXT.md`](docs/PROJECT_CONTEXT.md). The brief holds the
progress checklist. The project context holds the verified counts, the open
Clippy findings, hardware rules, and completion gates. Ignore September 2026
counts.

Refresh migration counts with `cargo xtask inventory` and
`cargo xtask source-audit`. The checked output is authoritative when a number in
documentation is older than the working tree.

For every completed controller-family port, update
[`docs/migration/ported-families.md`](docs/migration/ported-families.md) and the
checked inventory in `xtask/src/main.rs` in the same commit.
