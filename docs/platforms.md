# Native builds and device access

Install rustup, then run `cargo build --release --locked` from the project root.
Use `cargo run --release -- --gui` to open the desktop. The standalone CLI
without arguments runs a passive Haste 2 probe. Do not run the GUI as root.

| Target | Build prerequisites | Development package entry point |
| --- | --- | --- |
| Windows x64 | MSVC build tools and Windows SDK | `OpenRustyGB-GUI.cmd` |
| Linux x64 | glibc, system linker, xkbcommon development libraries, X11 or Wayland and a Vulkan or OpenGL ES driver | `./openrustygb-gui.sh` |
| macOS Apple silicon | Xcode Command Line Tools, arm64 Rust toolchain | `OpenRustyGB.app` |
| macOS Intel | Xcode Command Line Tools, x86_64 Rust toolchain | `OpenRustyGB.app` |

Run `cargo xtask portable` from a Git checkout to build a ZIP for the host.
The packager checks executable headers and verifies the ZIP before reporting
its path. Recheck a saved archive with `cargo xtask verify-portable <zip>`.
Keep its checksum next to the ZIP. See [verification details](../packaging/windows/README.md).

## Windows

  * OpenRustyGB uses the Windows HID driver for HID devices, including the wired HyperX Pulsefire Haste 2. Leave the mouse and keyboard drivers in place.
  * Raw USB transfers through `nusb` require the specific interface to use WinUSB. Running as administrator does not change the interface driver. If the interface uses another driver, OpenRustyGB cannot claim it.
  * Check the device and interface in Device Manager before troubleshooting. Replacing a driver can disable input or interfere with the manufacturer's software. Do not switch drivers just because a device is missing from the desktop HID list.

## Linux

On Debian and Ubuntu, build with `pkg-config`, `libxkbcommon-dev`,
`libxkbcommon-x11-dev`, `libxcb1-dev`, `libx11-dev`, `libx11-xcb-dev`,
`libxcb-xkb-dev` and `libwayland-dev`. GPUI uses wgpu for rendering.
For a virtual display, install `xvfb`, `xauth`, `libvulkan1`,
`mesa-vulkan-drivers` and `libgl1-mesa-dri`. The CLI and SDK server work
without a display.

The HID backend uses hidraw. Listing a device can succeed without permission
to open it. Check the node's permissions and the USB interface number before
granting access. For the wired Haste 2 only, the repository includes an
[optional udev rule](../packaging/linux/70-openrustygb-haste2.rules).
It tags only the lighting interface of USB device `03f0:0b97` for access by
the active local seat on systems with systemd-logind. It grants access to
other programs running in that session too. It is never installed automatically.

If the rule is needed, review it and install it from the checkout.

```sh
sudo install -m 0644 packaging/linux/70-openrustygb-haste2.rules /etc/udev/rules.d/
sudo udevadm control --reload-rules
```

Reconnect the mouse. To revoke the rule, remove only that file, reload the
rules and reconnect again. This targets hidraw only. Raw USB, serial, I2C
and platform-specific controllers have separate permission requirements.
See [udev matching rules](https://www.freedesktop.org/software/systemd/man/latest/udev.html).

## macOS

Build on the target Mac for one architecture at a time. Open the extracted
app in Finder. The bundled executable at `OpenRustyGB.app/Contents/MacOS/openrustygb`
opens the GUI with no arguments and accepts explicit CLI commands, including
`--help`. The development bundle has no distribution signature or notarization.
If macOS blocks a downloaded copy, build locally from reviewed source.

The HID backend uses IOKit via the [Rust hidra fork](../vendor/hidra/OPENRUSTYGB.md).
macOS may request Input Monitoring access. Review the application requesting
access before granting it. Close competing RGB tools before testing.

## Verification

Use `cargo run --release -- --gui --smoke-test` in a desktop session to render
the offline lighting editor and close automatically. This path has no hardware
or profile storage callbacks. A display is required. On headless Linux use
`LIBGL_ALWAYS_SOFTWARE=1 xvfb-run -a target/release/openrustygb --gui --smoke-test`
with Xvfb, xauth and Mesa installed.

[CI](../.github/workflows/rust-foundation.yml) checks the workspace and
packages on all four targets. It also exercises extracted profile storage
and the Unix desktop smoke test. See the [runner matrix](https://docs.github.com/en/actions/reference/runners/github-hosted-runners).
Windows GUI startup is checked locally. Cross-compiling alone cannot verify
permission prompts, physical transfers, hotplug, sleep or teardown.
