# Lighting effect plugins

`crates/openrustygb-plugins` runs lighting effects written as WebAssembly
modules. An effect computes RGB frames in memory. It cannot reach a device, and
this crate has no code that sends a frame to one.

This is contract version 1. It covers effects only. The component API, plugin
UI, virtual controllers, settings and SDK extensions in
[`ARCHITECTURE.md`](ARCHITECTURE.md) are not built.

## Manifest

A plugin is a `.orp.json` file with its module in the same folder:

```json
{
    "api_version": 1,
    "kind": "wasm-effect",
    "module": "wave.wasm",
    "name": "Wave"
}
```

- `kind` opts the plugin in. A manifest without `"kind": "wasm-effect"` stays
  metadata and is refused here.
- `module` is a plain `.wasm` file name in ASCII letters, digits, `.`, `-` and
  `_`. Paths are refused, so a manifest cannot point outside its folder.
- `name` is 1 to 128 characters without control characters.
- `version` and `description` are optional and used only by the desktop list.

Scanning the folder reads metadata only. **Render** rechecks the manifest
name, kind and module filename at its original location. The module bytes
are read at render time, so changing a file in place can change the preview.
The CLI can also open a `.wasm` file directly.

The desktop worker renders 75 frames of 32 simulated LEDs at 25 fps. The
five-second budget is checked between frames, with the guest limits below
applied to each call. Playback starts paused. Stepping and replaying use the
cached colors without running the guest again. No preview writes to hardware.

## Guest contract

The module must export these items and import nothing:

| Export | Type | Meaning |
| --- | --- | --- |
| `memory` | memory | The guest's only memory |
| `orp_abi_version` | `() -> i32` | Returns `1` |
| `orp_init` | `(led_count: i32) -> i32` | Returns the frame address, or `0` to decline the LED count |
| `orp_render` | `(time_ms: i64, color: i32) -> i32` | Writes one frame and returns `0`, or any other value for an error |

The host calls `orp_abi_version`, then `orp_init` once, then `orp_render` for
each frame. The frame is `led_count * 3` bytes in R, G, B order. Its address
stays the same for the life of the instance. `color` is `0x00RRGGBB`. `time_ms`
is the time the host chooses. Globals and memory keep their values between
frames.

Changing an export, a type or the frame layout needs a new contract version.

## Host use

```rust
let module = EffectModule::open(path)?;
let mut effect = module.instantiate(led_count, Limits::default())?;
let colors = effect.render(FrameInput { time, color })?;
```

`open` reads, validates and translates the module but runs no guest code. Guest
code first runs in `instantiate`. `render` reuses the instance and the host's
color buffer. After a failed `render` the effect stays stopped, because the
guest's memory may be inconsistent. Start a new instance to try again.

## Sandbox

The `wasmi` interpreter runs the module. There is no JIT, no WASI and no host
function, so a guest has no files, network, devices, clock or random source. A
module with any import or a start function is refused.

| Limit | Value |
| --- | --- |
| Manifest file | 64 KiB |
| Module file | 1 MiB |
| Guest memory | 4 MiB |
| LEDs per effect | 1 to 4096 |
| Interpreter stack | 256 KiB and 256 calls |
| Fuel for each guest call | 10,000,000 by default |
| Time for each guest call | 100 ms by default |

`Limits` changes the last two. The host grants fuel in slices of 100,000 and
checks the clock between slices, so a call can pass its deadline by about one
slice. Each limit applies to one call. The caller must bound the number of
frames.

Some limits of this design:

- Validation and translation have no deadline. The file size and `wasmi`'s
  strict structural limits bound them.
- A manifest or module that is a symbolic link is refused. A linked parent
  folder is allowed, because the user chose that path.
- `wasmi` is written in Rust but uses `unsafe` internally. The OpenRustyGB
  crates forbid it. Isolation depends on `wasmi` being correct, so follow its
  security advisories.
- The host does not check who wrote a module. There are no signatures.

Keep the `validate` feature of `wasmi` enabled. Without it, modules are not
validated.

## Rust sample

[`sample-effect`](../../crates/openrustygb-plugins/sample-effect/src/lib.rs) is
a separate Cargo workspace. The main build does not compile it and no built
module is checked in. To build it from the repository root:

```powershell
rustup target add wasm32-unknown-unknown
cargo build --release --target wasm32-unknown-unknown --manifest-path crates/openrustygb-plugins/sample-effect/Cargo.toml
cargo test -p openrustygb-plugins --test sample_effect -- --ignored
```

The last command loads the built module in the host. To install the sample, copy
`wave.orp.json` and
`sample-effect/target/wasm32-unknown-unknown/release/wave.wasm` into one folder.

The sample has no `unsafe` blocks. Its `#[unsafe(no_mangle)]` attributes set the
export names, which is why it cannot use the workspace's `forbid(unsafe_code)`.

## Checks

On Windows x64 with Rust 1.97.1 on 2026-12-26, the crate's tests passed in debug
and release builds, including the built sample. The fixtures in
[`tests/fixtures`](../../crates/openrustygb-plugins/tests/fixtures) are text and
cover a valid effect and one that never returns.

In a release build on that machine, the sample took about 0.1 ms per frame for
4096 LEDs and 2 µs for 100. The endless fixture used its default fuel in about
12 ms. Three hostile modules of 0.4 to 1 MB took at most 0.23 s to validate and
translate. No Linux or macOS run and no fuzzing has been done.
