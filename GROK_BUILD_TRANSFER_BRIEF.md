# OpenRustyGB progress

Continue from this file, [`AGENTS.md`](AGENTS.md), and
[`docs/PROJECT_CONTEXT.md`](docs/PROJECT_CONTEXT.md). The September 2026 note
that the port was near 101/197 is retired. Do not port another family.

The Rust workspace builds independently of the legacy OpenRGB checkout.
Keep pin `68d357ca6d6ba8c088170236ca9dfc53f3c5a045`. Run Cargo from the
workspace root with the pinned toolchain.

## Checklist

- [x] Inventory arithmetic: 205 families and 249 detector sources.
- [x] Compare the December registration catalog, including the NVAPI PCI table.
  See [hardware coverage](docs/migration/hardware-catalog.md) for the offline gates.
- [x] Add dedicated single-color CLI paths for the 18 HID registrations that lacked controls.
- [ ] Verify device behavior, recovery and teardown with owners. See the
  [limits for each route](docs/migration/hardware-catalog.md#dedicated-lighting-controls).
- [x] Each remaining controller family: matcher, packet or command builder,
  crate tests, guarded CLI, ledger row, native directory removed.
- [x] Profile, settings, and SDK round-trips in `crates/openrustygb-protocol`,
  compared with `crates/openrustygb-protocol/fixtures/`.
- [x] Native GPUI shell and a plugin manifest inspector that does not load Qt binaries.
- [x] Wired Haste 2 local setup editor, combined mouse and lighting profiles,
  and in-window input checks. See the [editor workflow](docs/architecture/peripheral-workflow.md).
- [x] Native C, C++, headers, Qt project files, and CMake descriptions deleted.
  `inventory --require-parity` is 205/205. `source-audit --require-rust-only`
  prints `Rust-only source-tree gate: PASS`. Keep `Controllers/.gitkeep`.
- [x] Windows, 2026-12-26. Formatting, strict offline workspace Clippy across
  all targets, workspace tests and `git diff --check` passed. Two default
  launches returned identical read-only probe output and exit 0.
- [x] The GUI opened and exited normally with a sample plugin directory.
- [x] Desktop and CLI share create-only color profiles. Verified persistence
  across processes and rejection of duplicate saves in an isolated directory.
- [x] Opt-in, loopback-only SDK discovery. A v6 client listed the Haste 2 and
  recovered from an invalid controller ID. Default discovery refuses lighting writes.
- [x] Added virtual SDK colors and profiles, a separately authorized single preview,
  bounded offline Wasm effects, and desktop brightness and cycle controls.
- [x] Replaced vendored libusb with `nusb`. Verified Windows x64 portable
  development ZIP checksums, imports, startup and clean exit after extraction.
- [x] Replaced the macOS HID C backend with a Rust hidra fork.
- [x] Added a hardware-free native desktop startup check and CI package checks
  for Windows x64, Linux x64, Apple silicon and Intel Macs.
- [ ] Review the [December behavior changes](docs/migration/december-2026.md).
- [x] Compared NGENUITY direct lighting with the wired Haste 2 driver. The owner
  confirmed a steady three-second magenta CLI preview and automatic reversion.
  See [the hardware record](docs/architecture/grounding.md#windows-check-on-2026-12-26).
- [ ] Input, DPI, polling, reconnect and full teardown remain unverified.
  Do not repeat hardware tests automatically.
- [ ] Verify transport behavior on each
  target. Finish SDK and persistence parity, plugins, product and installer
  validation. See the project context for limits.

Probes stay read-only. CLI lighting writes need explicit reversible or persistent consent.
The GUI sends a bounded preview only when the user presses its preview button.
Device-memory saves need `--confirm-persistent-write`. Do not commit, push, tag or publish
unless the owner asks.
