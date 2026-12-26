# Windows and Linux HID dependency

This directory is a Rust-only fork of
[`hidapi` 2.6.6](https://github.com/ruabmbua/hidapi-rs/tree/a55bfde11037a895b6d6d150aada6d96026abbbc),
taken from the crates.io package. Its [MIT license](LICENSE) and source
copyright notices are unchanged. OpenRustyGB uses it on Windows and Linux.
macOS uses [`hidra`](../hidra/OPENRUSTYGB.md). It is a third-party library
outside the application workspace.

The upstream package always builds `cc` and `pkg-config` and bundles the C
hidapi sources, even when only its Rust backends are enabled.

## Changes from 2.6.6

- Removed `build.rs`, the bundled `etc/hidapi` C tree, the C FFI modules, the
  macOS module and the libusb, FreeBSD, OpenBSD and illumos paths.
- Removed all Cargo features. Windows always uses the former `windows-native`
  backend. Linux always uses the former `linux-native-basic-udev` backend.
  Other targets fail to compile.
- Removed `check_error` and `wrap_sys_device`. Upstream compiles them only for
  the C backends.
- Removed the report descriptor tests and the helper only they used. Their
  fixtures are not in the published package.
- Updated crate comments to match and ran `cargo fmt` on `linux_native/ioctl.rs`.

The runtime code of both backends is unchanged. To review the fork, compare
`src` with the same directory in the published 2.6.6 package.
