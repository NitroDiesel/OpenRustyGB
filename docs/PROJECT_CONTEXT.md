# OpenRustyGB project context for agents

## Mission

OpenRustyGB is an all-Rust reimplementation of OpenRGB pinned to upstream commit
`68d357ca6d6ba8c088170236ca9dfc53f3c5a045`. Preserve the observable behavior,
features, protocols, layouts, compatibility surfaces, and platform support of
that version. Rebuild those ideas with Rust-owned architecture instead of
translating the C++ class graph line by line.

The final source tree and shipped artifacts must contain no C, C++,
Objective-C, native headers, Qt, qmake, native application CMake, or C/C++ FFI
dependency. The pinned C and C++ sources have been removed from this checkout.
The source audit does not cover native linkage in transitive dependencies.
A successful conversion replaces verified behavior before
deleting its native owner.

The public repository is
[`NitroDiesel/OpenRustyGB`](https://github.com/NitroDiesel/OpenRustyGB). `main`
is the published integration branch. `upstream` points to the original OpenRGB
repository; the parity target stays pinned unless the owner explicitly changes
it.

## Sources of truth

Read only the branch relevant to the task:

| Task | Authoritative context |
| --- | --- |
| Product behavior and parity boundary | [`PRODUCT.md`](../PRODUCT.md) |
| Runtime, SDK, persistence, plugin, UI, and crate design | [`architecture/ARCHITECTURE.md`](architecture/ARCHITECTURE.md) |
| Accepted architecture decisions and tradeoffs | [`architecture/arena-synthesis.md`](architecture/arena-synthesis.md) |
| Completed controller families and their evidence | [`migration/ported-families.md`](migration/ported-families.md) |
| Native-code removal and release rule | [`migration/rust-only-contract.md`](migration/rust-only-contract.md) |
| Live family, detector, and package counts | `cargo xtask inventory` |
| Live native-source count and Rust-only gate | `cargo xtask source-audit` |
| Cross-platform validation | [`.github/workflows/rust-foundation.yml`](../.github/workflows/rust-foundation.yml) |

When documentation and executable checks disagree, investigate the drift and
repair both in the same change. Do not make a stale count look current by
editing prose alone.

See the [December change tracker](migration/december-2026.md) before reviewing an existing driver.

## Progress

The GPUI desktop uses Rust 1.101.0. The 2026-12-26 device and portable ZIP
checks used Rust 1.97.1. Verify changed families against the pin before
extending the inventory.

- [x] The strict inventory counts 205/205 families, 249 detector sources and
  208 Rust driver packages. No native family directories or detector sources
  remain. Keep `Controllers/.gitkeep` so fresh checkouts retain the directory.
- [x] The source audit found zero native sources, headers, native build
  descriptions or prebuilt native binaries. The separate dependency audit
  checks resolved build scripts and link declarations on all four targets
  and the Wasm sample. See the [Rust checks](migration/rust-only-contract.md).
- [x] Formatting, strict workspace Clippy, workspace tests and
  `git diff --check` passed on Windows. CI now requires both strict xtask gates.
- [x] On Windows, the GPUI smoke check exits without creating settings.
  The simulated editor supports a full mouse and lighting profile round trip.
  The offline preview keeps profiles in memory and has no hardware callbacks.
- [x] Two no-argument launches exited 0 with identical Haste 2 probe output.
  The native GUI opened on the Plugins tab with a sample manifest folder and
  closed normally. These results predate the switch to GPUI 0.3.0 on Rust
  1.101.0. Repeat native interaction and packaging checks on each target.
- [x] Verified a [local Windows x64 portable ZIP](../packaging/windows/README.md)
  by checksum, extraction, import inspection and clean GUI startup and shutdown.
  The release-profile executable imports WinUSB, HID and VCRUNTIME140. The
  lockfile no longer contains `rusb` or `libusb1-sys`.
- [x] Verified color profiles across CLI processes and SDK v6 discovery,
  fragmented and pipelined requests and invalid-ID recovery over loopback.
- [x] CI runs native builds and tests on Windows x64, Linux x64, macOS arm64
  and macOS x64. See [platform checks](platforms.md) for the runtime tests.
- [x] The owner saw the wired Haste 2 wheel hold magenta for the three-second
  CLI preview and then revert. The earlier one-shot cyan test showed no
  visible change. No other hardware was tested.
  See [the hardware record](architecture/grounding.md#windows-check-on-2026-12-26).
- [ ] Mouse input, DPI, polling, reconnect and full teardown checks remain open.
- [ ] Linux and macOS device checks, full product behavior, release dependency
  and binary audits, and installation tests remain open.

## Current limitations and next checks

- The GUI groups HID products, refreshes the list on demand, checks
  `*.orp.json` metadata and can copy a report. No native plugins execute.
  Its only lighting command is a user-triggered three-second wheel preview
  for a unique exact Haste 2 match.
  The offline layout explorer covers Alloy Rise 75 regional layouts,
  QuadCast 2 S light positions and Cloud Flight 2 effects. It does not probe
  hardware or expand the set of writable devices. Optional local artwork on
  Windows is hash-checked before decoding and excluded from packages.
  Alternating blends between two colors using the same Rust sampler in the
  editor and wheel preview. Its second color lives in the optional profile
  extension. OpenRGB v6 readers still see the base color.
- Profile and settings codecs round-trip their fixtures and preserve the source
  spelling of finite fractional and exponent numbers. Plain integers must fit
  `i64`. The desktop and CLI can create and load named v6 JSON base colors.
  The optional OpenRustyGB object stores Solid, Breathe, Alternating or Spectrum,
  brightness, period and an optional [wired Haste 2 draft](architecture/peripheral-workflow.md).
  The desktop and CLI share this format. DPI, rate and button assignments
  stay local. Device readback and programming for these settings remain open.
  Input check counts focused window events across devices. It cannot measure
  an individual device's USB report rate.
- The SDK server binds to IPv4 loopback without client authentication. Default
  discovery polls for a unique Haste 2 and refuses changes. Virtual mode lets
  local clients list saved names and load base colors into a software wheel.
  Preview-once requires explicit confirmation and permits one three-second
  hardware preview within 30 seconds. See [SDK options](../README.md#local-sdk-server).
- The CLI and GPUI run bounded WebAssembly effects offline. See the
  [effect contract](architecture/effect-plugins.md). Desktop scans read metadata only.
  Render prepares the frame sequence on a worker.
- The [hardware catalog](migration/hardware-catalog.md) tracks individual
  registrations, platform guards and known matching gaps separately from
  controller-family counts. Inventory checks the catalog digest and owners.
- The Windows native HID backend cannot read input control reports for the
  Alienware AW3423DWF. This command refuses before I/O. Do not substitute
  feature reports or interrupt reads.
- The lockfile audit found no known vulnerabilities after the dependency
  updates. It flagged five unmaintained packages. Review replacements before
  release and repeat the audit as advisories change.
- Raw USB uses `nusb` and requires a WinUSB interface on Windows. The Haste 2
  uses the separate HID transport. No physical raw USB transfer was tested.
  The macOS transport uses a vendored Rust hidra fork. Verify exclusive access,
  report types, descriptors, immediate close and disconnect on a Mac.
  Keep the [dependency gate](migration/rust-only-contract.md) open meanwhile.
- Keep Haste 2 previews explicit and bounded. Close NGENUITY and its lighting
  services before testing. No additional physical tests are authorized.

Keep the pin at `68d357ca6d6ba8c088170236ca9dfc53f3c5a045`. Do not commit,
push, tag or publish an installer unless the owner asks.

## What has been built

The repository has a working Rust workspace with domain values, driver
capability traits, HID transport with feature-report reads and writes,
controller actors, a CLI integration path,
family-owned driver packages, packet-level tests, and checked migration audits.
The package inventory is complete. The ledger records the scope and evidence
available for each family. Live behavior remains unverified unless explicitly
documented.

Recent contracted keyboard families include Skyloong GK104 Pro, Anne Pro 2,
Ionico, XPG Summoner, Ducky, Thermaltake Poseidon Z RGB, Red Square Keyrox, and
Valkyrie VK99. The MSI Raider A18 laptop keyboard and lightbar family is also
contracted, along with the HP Omen 30L motherboard lighting controller.
The Acer Nitro HID keyboard and chassis LED profiles are contracted too.
The AOC GK500 keyboard family is contracted too.
The ledger contains the complete set and verification evidence.

HyperX Pulsefire Haste 2 support remains part of the product. Keep it presented
as ordinary device support, not as the repository description or GitHub About
tagline. Its exact transport and safety limits are defined in the architecture
document.

The README must continue to state that the project is experimental, may be
buggy, and lacks physical-device evidence where that is true. Carry the same
warning into any future prerelease notes.

## Controller-family migration loop

Use one owned family as the unit of contraction:

1. Map every native detector, reader, writer, lifecycle path, mode, range,
   layout, persistence action, and timing rule. Completion means every native
   behavior in that family has a named Rust destination or a documented reason
   it cannot yet move.
2. Implement the matcher, typed settings, serializer, controller description,
   and transport transaction in `crates/drivers/<family>`. Preserve wire
   behavior while replacing undefined memory, unchecked ranges, and ambiguous
   endpoint selection with deterministic validation.
3. Add packet goldens, matcher negatives, layout checks, invalid-input tests,
   and transport failure tests. Wire a read-only CLI probe and explicit guarded
   commands through `openrustygb-app`.
4. Run focused crate and application checks. Use a matching physical device
   when available, starting with a read-only probe. Record hardware absence or
   the exact live result without inference.
5. Run the full workspace gates. Delete only that family’s native files after
   the Rust path passes. Remove empty directories with exact validated paths.
6. Add the family and detector to `xtask/src/main.rs`, append its evidence to
   the port ledger, rerun the audits, commit with Codex attribution when Codex
   authored material changes, push to `main`, and wait for cross-platform CI.

The Valkyrie migration added the narrow HID feature-report reader needed by
controllers that pair feature writes with acknowledgements. Keep that API
report-ID driven and use it only where the native protocol performs a feature
read.

## Hardware safety

- Enumeration and probe commands are read-only. State that explicitly in their
  output.
- Match the full endpoint identity required by upstream. Refuse ambiguous
  matches instead of selecting the first device.
- Require `--confirm-reversible-write` for CLI lighting changes. The desktop
  permits only the explicit three-second preview button for the matched wheel.
- Require `--confirm-persistent-write` for save, profile-memory, firmware-mode,
  or potentially retained hardware-effect changes.
- Keep firmware updates, resets, arbitrary reports, and persistent device-memory
  operations outside a lighting port unless the owner explicitly scopes and
  authorizes them.
- Claim live success only after an actual matching device completes the test.
  Preserve pointer, button, wheel, DPI, polling, reconnect, and teardown
  behavior when validating a mouse lighting path.

## Required local gates

Run from the repository root:

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --quiet -- -D warnings
cargo test --workspace --quiet
cargo xtask inventory
cargo xtask source-audit
cargo xtask source-audit --require-rust-only
cargo xtask dependency-audit
git diff --check
```

`cargo xtask inventory --require-parity` and
`cargo xtask source-audit --require-rust-only` both pass on this checkout.
Treat a later failure as a regression. A source audit cannot certify
dependencies or binaries. Inspect release linkage separately.

## Publication boundary

Do not publish an installer, tag, or parity release while either release gate
is blocked. The eventual release must provide verified Windows, Linux, and
macOS installers comparable to OpenRGB’s release surface. Test installation,
launch, a real product mode, SDK and persistence behavior, uninstall, checksums,
SBOMs, and signing or notarization status before calling those assets ready.

Use `Co-authored-by: Codex <codex@openai.com>` on material Codex-authored
commits. Preserve published history; attribution is added to new commits rather
than rewriting old ones.

## Handoff completion

Before ending an agent run, leave the repository in one of two observable
states:

- a verified, committed, pushed increment with its GitHub Actions result; or
- an uncommitted diagnostic state that identifies the exact blocker, preserves
  the native behavior oracle, and lists the next safe check.

Report the current inventory and release-gate state. Never describe the whole
rewrite as complete while either checked gate remains blocked.
