# Rust-only migration contract

The final OpenRustyGB codebase must contain no C, C++, Objective-C, native
headers, Qt project/UI resources, CMake files, qmake files, or production
dependency that compiles or links native application code.

## Sequence

1. Keep the pinned upstream implementation only as an unshipped reference.
2. Port one owned feature or controller family to Rust.
3. Prove compatibility with protocol fixtures, state tests, and hardware
   evidence where the feature touches a physical device.
4. Delete the replaced native implementation and its obsolete build entries.
5. Repeat until the feature ledger, driver inventory, and platform matrix pass.
6. Delete the remaining reference tree and run the final source and dependency
   audits before building release artifacts.

Deleting native code before its Rust replacement passes would remove product
behavior rather than convert it, so contraction happens only after verification.

## Required gates

`cargo xtask inventory --require-parity` rejects an incomplete controller-family
port. `cargo xtask source-audit --require-rust-only` rejects native source,
headers, Qt resources, native build descriptions and prebuilt native libraries.

`cargo xtask dependency-audit` reads locked Cargo metadata for each supported
desktop target and the separate Wasm sample. It checks build scripts and
native link declarations against [reviewed crate versions](../../xtask/src/reviewed-build-scripts.txt).
Review the source and active features before adding or changing an entry.
The Rust `cc` helper appears in the Linux build graph because
`wayland-backend` depends on it unconditionally. The audit rejects the
`log` feature that compiles C helpers and any other dependency using `cc`.
Cargo's lockfile also includes inactive dependencies for other platforms.

The GPUI desktop selects the platform crates directly. On Windows, the Rust
build script passes the common-controls manifest to the MSVC linker. The
dependency audit checks its path and SHA-256. On Linux, the
[platform manifest](../../vendor/gpui_platform_linux/README.md) selects Rust
font matching and omits the Wayland logging shims. The Windows renderer
compiles HLSL with the Windows SDK. The Mac renderer generates Metal shader
layout declarations in the build directory and uses runtime shader compilation.
No vendor device artwork is packaged.

`cargo xtask portable` checks library directives from the Cargo build and
the packaged executable's direct and delay-loaded imports. The `--exe`
option and `verify-portable` only have the executable for these checks.
System libraries and toolchain runtimes such as Windows HID, VCRUNTIME,
glibc and Apple frameworks remain necessary. A Rust application can call
those APIs without shipping their implementations. These checks cannot
identify every statically linked object or library opened at runtime.

The [Windows import list](../../xtask/src/portable/windows-imports.txt)
includes GPUI's Direct3D, DirectComposition, DirectWrite, Windows Runtime
and desktop APIs. The destination list uses the Windows ICU forwarder for
`u_strlen`. The [Linux import list](../../xtask/src/portable/linux-imports.txt)
includes XCB, xkbcommon and xkbcommon-x11 for the desktop backends.
The verifier checks exact library names and reports all unknown imports
in one failure. The package does not include copies of these libraries.

USB uses `nusb`. Windows and Linux use the [Rust HID backends](../../vendor/hidapi/OPENRUSTYGB.md).
macOS uses the [Rust hidra fork](../../vendor/hidra/OPENRUSTYGB.md).
Keep the dependency gate open until native tests verify exclusive open, interrupt input, control reports, descriptors,
interface matching, and teardown on immediate close or disconnect. Release
binaries, other platforms and feature parity still need independent verification.
Publication requires explicit owner authorization.
