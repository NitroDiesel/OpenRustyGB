# OpenRustyGB

OpenRustyGB is an experimental Rust reimplementation of [OpenRGB](https://github.com/CalcProgrammer1/OpenRGB/tree/68d357ca6d6ba8c088170236ca9dfc53f3c5a045)
for Windows, Linux and macOS. It includes a native GPUI desktop, CLI, local SDK
server and offline WebAssembly lighting effects.

Application code, device drivers and build tooling are Rust. The project
includes no C or C++ implementation. The desktop uses each system's graphics,
input and runtime libraries. See [how the Rust checks work](docs/migration/rust-only-contract.md).

The December 2026 inventory maps 205 controller families to Rust packages.
Most drivers still need physical testing. The desktop currently offers lighting
previews for the wired HyperX Pulsefire Haste 2. Other drivers have varying CLI
and offline support. See the [driver ledger](docs/migration/ported-families.md)
and [remaining differences](docs/migration/december-2026.md).

## Find hardware offline

Open **Inventory → Catalog** and search by model, driver or ID. The
[hardware catalog](docs/migration/hardware-catalog.md) covers 2,314 entries
from December and the local wired Haste 2. Entries include aliases, separate
interfaces and platform variants. A match identifies a candidate. It does
not establish that lighting controls work.

These commands search the same data without opening a device.

```sh
openrustygb list-hardware "ROG Azoth"
openrustygb match-hid 03F0 0B97 2 FF90 FF00
openrustygb match-pci 8086 E20B 1849 6020
openrustygb plan-lighting 2516 014F 11CCFF
```

For the [18 dedicated HID routes](docs/migration/hardware-catalog.md#dedicated-lighting-controls),
`plan-lighting` shows what a single-color change will do and which consent flag
it needs. The plan opens no devices. Some models automatically store changes.

## Build and run

Install Rust with rustup and the [platform build tools](docs/platforms.md).
This checkout pins Rust 1.101.0 for GPUI 0.3.0.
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

To try the desktop without accessing hardware, run
`cargo run --locked -p openrustygb --example offline_preview`. The example
simulates a wired Haste 2, disables hardware commands and keeps profiles in
memory until the window closes. **Play 3 s on screen** runs the same
timed preview without sending any lighting commands.

Start on **Devices**. Choose a callout on the wired Pulsefire Haste 2 to
open its editor. **Performance** lets you adjust up to five DPI stages and
compare report intervals. In **Buttons**, select a button on the mouse,
choose an assignment and switch to **Test** to try the draft in the window.
The primary click stays fixed. DPI, rate and button assignments are local
profile settings. The app does not read or write these settings on the
mouse or remap system input.

Choose **Lighting** to edit the wheel on screen. Each of the eight **Looks**
sets the effect, colors, brightness and timing together. Fine-tune the result
in the color field or enter a six-digit hex code. The band of light shows the
current color at the wheel and upcoming colors to its right. Drag the band
or focus it and use the arrow keys to move through the cycle. The strip under
the preview button shows the first three seconds.
In Spectrum, **Keep as solid** captures the current hue at the selected
brightness. Undo takes you back to the moving effect.
**Reduce motion** holds the on-screen effect still and stops transitions.
It leaves the selected effect and the hardware preview timing unchanged.

Choose **Original** or press Ctrl+B to compare with the last saved or loaded
lighting, then choose **Edit** or press Esc to return to your draft.
Ctrl+Z undoes a change and Ctrl+Shift+Z restores it.
On **Profiles**, Ctrl+F searches saved profiles by name. Enter loads a
single match into the editor. Use Command instead of Ctrl on macOS.
See the [lighting workflow](docs/architecture/lighting-workflow.md) for
the scope of the preview and the design references.

The desktop groups HID collections by product name and USB IDs.
On **Inventory**, use Ctrl+F (Command+F on macOS) to filter the device list.
Use **Plugins** to check manifests and preview effects offline. Use **Report**
to copy diagnostics.
Press F5 or choose Refresh to check for connected products
again. A failed check marks the previous list as stale. A listing does not
establish lighting support. Plugin scans inspect metadata only.

With one matching wired HyperX Pulsefire Haste 2, quit NGENUITY, choose a
wheel color and press **Preview for 3 s**. Opening the window, selecting
a color and refreshing the list send no lighting commands. The preview
streams Solid, Breathe, Alternating or Spectrum at 25 frames per second, then
stops without saving to the device. In a CLI test using
the same driver, the wheel returned to its previous lighting afterward.

Choose **Inventory → Input check** to see the keys currently held and count
clicks and scrolling in the test area. Esc releases keyboard focus. Leaving
the page clears the counters. Events from different devices are combined.

Choose **Inventory → Layouts** to compare Alloy Rise 75 keyboard layouts,
inspect the QuadCast 2 S light grid or compare Cloud Flight 2 effects. These
offline references work without plugging in a device. They do not indicate
that a product was detected or that OpenRustyGB can control it.

On Windows, the explorer and the wide Haste 2 view can display pictures from an
existing NGENUITY installation. The app reads local resources as data and
checks their SHA-256 hashes before decoding. The black or white shell selector
only changes the picture. The wheel diagram and layout details work without
the images. Packages omit vendor artwork and NGENUITY does not need to run.

## Mouse and lighting profiles

Choose **Profiles**, select **Mouse + lighting** or **Lighting only**,
enter a new name and choose **Save**. Loading a lighting-only profile
keeps your mouse edits.
Loading a profile changes the on-screen editor. **Revert** restores the last
saved or loaded settings, or the initial settings if you started from scratch.
Choose **Alternating** to blend between two colors and back over one cycle.
Profiles work offline. The following commands use the same files as the desktop.

```sh
cargo run -p openrustygb -- save-color-profile "Desk light" 1234AB
cargo run -p openrustygb -- save-mouse-profile FPS "Desk light" 400,850,1600 2 4000 3=mute 6=cycle_dpi
cargo run -p openrustygb -- show-mouse-profile FPS
cargo run -- save-lighting-profile "Slow pulse" 00BBFF breathe 75 3000
cargo run -- save-lighting-profile "Aurora" 00E5CF alternating AC7AFF 85 4000
cargo run -- show-lighting-profile "Slow pulse"
cargo run -p openrustygb -- list-profiles
cargo run -p openrustygb -- show-color-profile "Desk light"
```

The app stores OpenRGB v6 JSON base colors in the `profiles` subfolder of
`%APPDATA%\OpenRustyGB` on Windows, `~/Library/Application Support/OpenRustyGB`
on macOS and `$XDG_CONFIG_HOME/OpenRustyGB` on Linux (default
`~/.config/OpenRustyGB`). Set `OPENRUSTYGB_CONFIG_DIR` to an absolute path to
use a separate directory. Saving always creates a new file. An optional
`openrustygb` object stores effect, brightness, cycle length and, for
Alternating, `second_color`. Profiles without that object open as solid colors.
The [mouse profile format](docs/architecture/peripheral-workflow.md) adds
an optional wired Haste 2 setup. In the example above, FPS inherits the
lighting from Desk light and starts at stage 2 (850 DPI) and 4000 Hz.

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
plugin folder in the desktop never starts a module. In **Plugins**, drop the
folder containing the manifest and module. Choose **Render** to prepare three
seconds of colors, then **Play** or step through individual frames.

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
