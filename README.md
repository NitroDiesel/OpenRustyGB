# OpenRustyGB

OpenRustyGB is an experimental Rust reimplementation of [OpenRGB](https://github.com/CalcProgrammer1/OpenRGB/tree/68d357ca6d6ba8c088170236ca9dfc53f3c5a045)
for Windows, Linux and macOS. It includes a native egui desktop, CLI, local SDK
server and offline WebAssembly lighting effects.

Application code, device drivers and build tooling are Rust. The project
includes no C or C++ implementation. The desktop uses each system's graphics,
input and runtime libraries. See [how the Rust checks work](docs/migration/rust-only-contract.md).

The December 2026 inventory maps 205 controller families to Rust packages.
Most drivers still need physical testing. The desktop currently offers lighting
previews for the wired HyperX Pulsefire Haste 2. Other drivers have varying CLI
and offline support. See the [driver ledger](docs/migration/ported-families.md)
and [remaining differences](docs/migration/december-2026.md).

## Build and run

Install Rust with rustup and the [platform build tools](docs/platforms.md).
The first build downloads dependencies and the pinned toolchain.

```sh
git clone https://github.com/NitroDiesel/OpenRustyGB.git
cd OpenRustyGB
cargo run --locked --release -- --gui
```

For a native ZIP, run `cargo xtask portable` from a Git checkout. The command
builds for the current platform and verifies the resulting development package.
No Qt installation or separate OpenRGB source tree is required.

## Desktop

The desktop groups HID collections by product name and USB IDs.
Use Ctrl+F (Command+F on macOS) to filter, drop a plugin folder to check its manifests, or copy a
diagnostic report. Press F5 or choose Refresh to check for connected products
again. A failed check marks the previous list as stale. A listing does not
establish lighting support. Plugin scans inspect metadata only.

With one matching wired HyperX Pulsefire Haste 2, quit NGENUITY, choose a
wheel color and press **Preview for 3 seconds**. Opening the window, selecting
a color and refreshing the list send no lighting commands. The preview
streams Solid, Breathe or Spectrum at 25 frames per second, then stops without saving to the device. In a CLI test using
the same driver, the wheel returned to its previous lighting afterward.

In the wide Windows layout, an exact match can show the black or white Haste 2
artwork from an existing NGENUITY installation. The app reads two known images as
data and checks their SHA-256 hashes before decoding. The shell selector affects
only the picture. A wheel diagram works without the images. Packages omit vendor artwork, and NGENUITY does not need to run.

## Lighting profiles

Choose **Profiles**, select a color, enter a name and choose **Save as new**.
Loading a profile changes the color picker only. Profiles work offline without
a connected mouse. The following commands use the same files as the desktop.

```sh
cargo run -p openrustygb -- save-color-profile "Desk light" 1234AB
cargo run -- save-lighting-profile "Slow pulse" 00BBFF breathe 75 3000
cargo run -- show-lighting-profile "Slow pulse"
cargo run -p openrustygb -- list-profiles
cargo run -p openrustygb -- show-color-profile "Desk light"
```

The app stores OpenRGB v6 JSON base colors in the `profiles` subfolder of
`%APPDATA%\OpenRustyGB` on Windows, `~/Library/Application Support/OpenRustyGB`
on macOS and `$XDG_CONFIG_HOME/OpenRustyGB` on Linux (default
`~/.config/OpenRustyGB`). Set `OPENRUSTYGB_CONFIG_DIR` to an absolute path to
use a separate directory. Saving always creates a new file. An optional
`openrustygb` object stores effect, brightness and cycle length. Profiles without
that object open as solid colors. Controller-specific settings remain separate.

## Local SDK server

`cargo run -- --server` starts read-only discovery on 127.0.0.1 port 6742.
Use `--server-port 0` for a free port. Stop with Ctrl+C. The server polls for a
unique wired Haste 2 every two seconds. Black stands in for its unknown color.
Default discovery refuses writes and keeps saved profiles private.

Local clients do not authenticate. Use these optional modes only if you trust
other processes on your computer.

- `--server --virtual` exposes saved profile names and base colors to local
  clients. They can load colors and send updates to a software wheel. This
  mode has no hardware access and does not write profile files.
- `--server --preview-once --confirm-reversible-write` lets the first valid
  local color command within 30 seconds start one three-second hardware preview.
  Changing the matched device revokes permission.

## Offline effect rendering

Use `cargo run -- render-effect wave.orp.json 12 00BBFF 25` with the
[compiled sample](docs/architecture/effect-plugins.md). The sandbox accepts
import-free WebAssembly effects. Frames go to standard output. Scanning a
plugin folder in the desktop never starts a module.

## Experimental status

OpenRustyGB is under active development and may still contain serious bugs.
Automated CI, protocol fixtures, and packet-level tests do not replace testing
on physical hardware. Unless a device has recorded live-hardware evidence, its
Rust driver should be treated as unverified: it may behave incorrectly, fail to
work, or carry the usual risks of reverse-engineered hardware control. Do not
rely on this development build for production use.

The pinned C and C++ sources have been removed from this working tree.
`cargo xtask inventory --require-parity` and
`cargo xtask source-audit --require-rust-only` both pass here. There are no supported installers or parity release yet.
See [platform setup and local verification](docs/platforms.md). Raw USB now uses `nusb` and requires WinUSB on Windows.
HID devices use a separate transport. The macOS backend uses the Rust hidra fork and still needs native testing. Release dependencies and binaries still require a separate audit.

See [PRODUCT.md](PRODUCT.md),
[the accepted architecture](docs/architecture/ARCHITECTURE.md), and
[the architecture comparison](docs/architecture/arena-synthesis.md) for the
current contract. Cloud agents should begin with
[the project context](docs/PROJECT_CONTEXT.md).

## Upstream OpenRGB reference

The [upstream source](https://github.com/CalcProgrammer1/OpenRGB/tree/68d357ca6d6ba8c088170236ca9dfc53f3c5a045) provides the compatibility reference. See [LICENSE](LICENSE) for the GPL terms.
