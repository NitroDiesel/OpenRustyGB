# Contributing to OpenRustyGB

Open a pull request against [main](https://github.com/NitroDiesel/OpenRustyGB).
The [December change tracker](docs/migration/december-2026.md) lists upstream
behavior that still needs comparison. Include the upstream revision, platform
and exact device model when reporting differences. Omit serial numbers, device
paths, network credentials and private profiles from public reports.

## Development checks

Use the pinned Rust toolchain and run these from the workspace root.

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo xtask inventory --require-parity
cargo xtask source-audit --require-rust-only
```

For a graphical session, `cargo run -- --gui --smoke-test` opens the offline
editor and closes it automatically. See [platform setup](docs/platforms.md).
The [Wasm sample](docs/architecture/effect-plugins.md) has its own build and test.

## Hardware contributions

Keep detection read-only. Test packet bytes, invalid inputs, duplicate matches,
disconnection and cleanup with fixtures. Include a separate account of what was
verified on a real device and what remains untested. Never include hardware
writes in automated tests. Follow the [driver port checklist](docs/PROJECT_CONTEXT.md#controller-family-migration-loop)
and update the [driver ledger](docs/migration/ported-families.md) and checked
inventory together when adding a controller family.
